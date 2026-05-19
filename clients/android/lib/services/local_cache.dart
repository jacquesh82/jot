import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:path_provider/path_provider.dart';
import 'package:shared_preferences/shared_preferences.dart';

/// Cache local read-only pour basculer en mode hors-ligne sans perdre
/// l'accès aux données déjà vues. JSON dans `SharedPreferences` (listes), bytes
/// dans des fichiers (blobs notes — souvent volumineux pour l'audio).
class LocalCache {
  LocalCache._();
  static final instance = LocalCache._();

  static const _kBoards = 'cache.boards';
  static String _kNotes(String boardId) => 'cache.notes.$boardId';
  static String _kJournalDates = 'cache.journal_dates';

  Future<SharedPreferences> get _prefs => SharedPreferences.getInstance();

  Future<Directory> _blobsDir() async {
    final base = await getApplicationSupportDirectory();
    final dir = Directory('${base.path}/blob-cache');
    if (!await dir.exists()) await dir.create(recursive: true);
    return dir;
  }

  // ── Boards ─────────────────────────────────────────────────────────────────

  Future<void> putBoards(List<Map<String, dynamic>> raw) async {
    final p = await _prefs;
    await p.setString(_kBoards, jsonEncode(raw));
  }

  Future<List<Map<String, dynamic>>?> getBoards() async {
    final p = await _prefs;
    final s = p.getString(_kBoards);
    if (s == null) return null;
    return (jsonDecode(s) as List).cast<Map<String, dynamic>>();
  }

  // ── Notes (par board) ──────────────────────────────────────────────────────

  Future<void> putNotes(String boardId, List<Map<String, dynamic>> raw) async {
    final p = await _prefs;
    await p.setString(_kNotes(boardId), jsonEncode(raw));
  }

  Future<List<Map<String, dynamic>>?> getNotes(String boardId) async {
    final p = await _prefs;
    final s = p.getString(_kNotes(boardId));
    if (s == null) return null;
    return (jsonDecode(s) as List).cast<Map<String, dynamic>>();
  }

  // ── Blobs (octets bruts, déjà chiffrés) ────────────────────────────────────

  Future<File> _blobFile(String noteId) async =>
      File('${(await _blobsDir()).path}/$noteId.bin');

  Future<void> putBlob(String noteId, Uint8List bytes) async {
    await (await _blobFile(noteId)).writeAsBytes(bytes, flush: true);
  }

  Future<Uint8List?> getBlob(String noteId) async {
    final f = await _blobFile(noteId);
    if (!await f.exists()) return null;
    return Uint8List.fromList(await f.readAsBytes());
  }

  Future<void> deleteBlob(String noteId) async {
    final f = await _blobFile(noteId);
    if (await f.exists()) await f.delete();
  }

  // ── Journal : nom du board id caché en SecureStore, dates connues ───────────

  Future<void> putJournalDates(List<String> dates) async {
    final p = await _prefs;
    await p.setStringList(_kJournalDates, dates);
  }

  Future<List<String>?> getJournalDates() async {
    final p = await _prefs;
    return p.getStringList(_kJournalDates);
  }

  Future<void> clear() async {
    final p = await _prefs;
    for (final k in p.getKeys().where((k) => k.startsWith('cache.'))) {
      await p.remove(k);
    }
    final dir = await _blobsDir();
    if (await dir.exists()) await dir.delete(recursive: true);
  }
}
