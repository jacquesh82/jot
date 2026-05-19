import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../models/board.dart';
import '../models/device.dart';
import '../models/identity.dart';
import '../models/note.dart';
import '../services/api_client.dart';
import '../services/crypto.dart';
import '../services/local_cache.dart';
import '../services/secure_storage.dart';

// ── infrastructure ───────────────────────────────────────────────────────────

final apiClientProvider = FutureProvider<ApiClient>((ref) async {
  final c = await ApiClient.create();
  c.onUnauthorized = () {
    // Surfaces a 401 to the rest of the app; UI layer triggers re-link.
    ref.read(authStateProvider.notifier).state = AuthState.loggedOut;
  };
  return c;
});

// ── auth / session ───────────────────────────────────────────────────────────

enum AuthState { unknown, loggedOut, loggedIn }

final authStateProvider = StateProvider<AuthState>((_) => AuthState.unknown);

final bootstrapProvider = FutureProvider<AuthState>((ref) async {
  final tok = await SecureStore.token();
  final state = (tok == null || tok.isEmpty) ? AuthState.loggedOut : AuthState.loggedIn;
  ref.read(authStateProvider.notifier).state = state;
  return state;
});

// ── identity ─────────────────────────────────────────────────────────────────

final meProvider = FutureProvider<Identity>((ref) async {
  final api = await ref.watch(apiClientProvider.future);
  return api.me();
});

// ── boards / notes ───────────────────────────────────────────────────────────

final boardsProvider = FutureProvider<List<Board>>((ref) async {
  final api = await ref.watch(apiClientProvider.future);
  final cache = LocalCache.instance;
  try {
    final boards = await api.boards();
    await cache.putBoards([for (final b in boards) _boardToJson(b)]);
    return boards;
  } catch (_) {
    final cached = await cache.getBoards();
    if (cached == null) rethrow;
    return [for (final j in cached) Board.fromJson(j)];
  }
});

Map<String, dynamic> _boardToJson(Board b) => b.toJson();

final selectedBoardProvider = StateProvider<Board?>((_) => null);

final notesProvider =
    FutureProvider.family<List<Note>, String>((ref, boardId) async {
  final api = await ref.watch(apiClientProvider.future);
  final cache = LocalCache.instance;
  try {
    final notes = await api.notes(boardId);
    await cache.putNotes(boardId, [for (final n in notes) _noteToJson(n)]);
    return notes;
  } catch (_) {
    final cached = await cache.getNotes(boardId);
    if (cached == null) rethrow;
    return [for (final j in cached) Note.fromJson(j)];
  }
});

Map<String, dynamic> _noteToJson(Note n) => {
      'id': n.id,
      'note_type': n.noteType,
      'position': n.position,
      'shared': n.shared,
      'encrypted': n.encrypted,
      'schema_version': n.schemaVersion,
      if (n.titleB64 != null) 'title_b64': n.titleB64,
      if (n.snippet != null) 'snippet': n.snippet,
      'is_journal': n.isJournal,
      if (n.journalDate != null) 'journal_date': n.journalDate,
    };

/// Wrapper noteBlob qui passe par le cache quand le réseau échoue. Lecture
/// seulement — toute modification doit aller au serveur.
Future<Uint8List> cachedNoteBlob(ApiClient api, String noteId) async {
  try {
    final blob = await api.noteBlob(noteId);
    await LocalCache.instance.putBlob(noteId, blob);
    return blob;
  } catch (_) {
    final cached = await LocalCache.instance.getBlob(noteId);
    if (cached == null) rethrow;
    return cached;
  }
}

// ── journal ──────────────────────────────────────────────────────────────────

/// First non-empty line, stripped of leading `#`/markdown decoration, truncated.
/// Returns null when no usable title could be extracted (empty/null text).
String? _titleOf(String? raw) {
  if (raw == null) return null;
  for (final line in raw.split('\n')) {
    final t = line.trim();
    if (t.isEmpty) continue;
    final cleaned = t
        .replaceFirst(RegExp(r'^#{1,6}\s+'), '')
        .replaceFirst(RegExp(r'^[-*]\s+\[[ xX]\]\s*'), '')
        .replaceFirst(RegExp(r'^[-*>]\s+'), '')
        .trim();
    if (cleaned.isEmpty) continue;
    return cleaned.length > 60 ? cleaned.substring(0, 60) : cleaned;
  }
  return null;
}

class JournalEntry {
  final String noteId;
  final String boardId;
  final String label;
  final String subtitle;
  /// Decrypted note body (sans la ligne de titre `# X`) ou null si la note
  /// n'a pas pu être déchiffrée.
  final String? content;
  final String? journalDate; // YYYY-MM-DD
  const JournalEntry({
    required this.noteId,
    required this.boardId,
    required this.label,
    required this.subtitle,
    required this.content,
    required this.journalDate,
  });
}

/// Renvoie le boardId du journal (cache SecureStore). Fallback : POST /journal
/// pour aujourd'hui (idempotent) puis cache du board_id.
Future<String?> _resolveJournalBoardId(ApiClient api) async {
  var boardId = await SecureStore.journalBoardId();
  if (boardId != null) return boardId;
  final now = DateTime.now();
  final today = '${now.year.toString().padLeft(4, '0')}-'
      '${now.month.toString().padLeft(2, '0')}-'
      '${now.day.toString().padLeft(2, '0')}';
  try {
    final r = await api.openJournal(today);
    boardId = r['board_id'] as String?;
    if (boardId != null) await SecureStore.setJournalBoardId(boardId);
    return boardId;
  } catch (_) {
    return null;
  }
}

/// Strip a leading H1 line (`# Title\n[blank line]?`) from a markdown body —
/// le titre est déjà affiché par la carte journal, on évite le doublon.
String stripLeadingTitle(String content) {
  final lines = content.split('\n');
  var i = 0;
  while (i < lines.length && lines[i].trim().isEmpty) {
    i++;
  }
  if (i >= lines.length) return content;
  if (!RegExp(r'^#\s+.+$').hasMatch(lines[i].trim())) return content;
  i++;
  if (i < lines.length && lines[i].trim().isEmpty) i++;
  return lines.sublist(i).join('\n');
}

final journalNotesProvider = FutureProvider<List<JournalEntry>>((ref) async {
  final api = await ref.watch(apiClientProvider.future);
  final boardId = await _resolveJournalBoardId(api);
  if (boardId == null) return const [];
  final notes = await api.notes(boardId);
  final out = <JournalEntry>[];
  for (final n in notes) {
    // 3-state load:
    //   * non-null + non-empty → contenu déchiffré
    //   * non-null + vide       → entrée légitime mais vide (jamais écrite)
    //   * null                  → vrai échec de déchiffrement (mauvaise clé)
    String? content;
    try {
      final blob = await cachedNoteBlob(api, n.id);
      if (blob.isEmpty) {
        content = ''; // entrée vide, pas illisible
      } else {
        final dek = await JotCrypto.instance.deriveDek(boardId, n.id);
        final pt = await JotCrypto.instance.decrypt(dek, blob);
        content = utf8.decode(pt);
      }
    } catch (_) {
      content = null;
    }
    final title = _titleOf(content) ?? _titleOf(n.snippet);
    out.add(JournalEntry(
      noteId: n.id,
      boardId: boardId,
      journalDate: n.journalDate,
      label: title ?? '#${n.id.substring(0, 8)}',
      subtitle: n.journalDate ?? '#${n.id.substring(0, 8)}',
      content: content == null ? null : stripLeadingTitle(content),
    ));
  }
  // Tri décroissant par date (plus récent en haut).
  out.sort((a, b) => (b.journalDate ?? '').compareTo(a.journalDate ?? ''));
  return out;
});

/// Sous-vue filtrée par date (YYYY-MM-DD). Aucune requête supplémentaire :
/// dérive de [journalNotesProvider].
final journalEntriesForDateProvider =
    Provider.family<AsyncValue<List<JournalEntry>>, String>((ref, date) {
  return ref.watch(journalNotesProvider).whenData(
        (all) => all.where((e) => e.journalDate == date).toList(),
      );
});

// ── tasks (todo blocks aggregated across notes) ──────────────────────────────

class TaskItem {
  final String noteId;
  final String boardId;
  final int lineIndex;
  final String text;
  final bool done;
  const TaskItem({
    required this.noteId,
    required this.boardId,
    required this.lineIndex,
    required this.text,
    required this.done,
  });
}

/// Matches task lines tolerantly so manual typing on mobile (where users
/// often skip the space inside `[ ]` or after the bullet) still works:
/// `- [ ] foo`, `-[] foo`, `* [x] foo`, `-[X]foo`, indented, mixed-case.
final RegExp _taskRe = RegExp(r'^(\s*[-*]\s*)\[\s*([xX]?)\s*\]\s*(.*)$');

bool isTaskLine(String line) => _taskRe.hasMatch(line);

/// Returns the line with its checkbox flipped between `[ ]` and `[x]`.
/// Always emits the canonical `- [ ] ` / `- [x] ` form so the next toggle is
/// unambiguous and the preview renders cleanly.
String toggleTaskLine(String line) {
  final m = _taskRe.firstMatch(line);
  if (m == null) return line;
  final wasDone = (m.group(2) ?? '').toLowerCase() == 'x';
  final bullet = m.group(1)!.trimRight();
  final prefix = bullet.endsWith('-') || bullet.endsWith('*')
      ? '$bullet '
      : bullet;
  return '$prefix[${wasDone ? ' ' : 'x'}] ${m.group(3) ?? ''}';
}

/// Aggregates every task line across every note the user can read. Notes are
/// stored as a single encrypted blob, so we have to decrypt each one and scan
/// its lines — there is no server-side query for that. Cached by Riverpod.
final tasksProvider = FutureProvider<List<TaskItem>>((ref) async {
  final api = await ref.watch(apiClientProvider.future);
  // GET /boards exclut board_kind='journal' — on récupère son id séparément
  // pour que les `- [ ]` dans les notes du journal apparaissent ici aussi.
  final regular = await api.boards();
  final boards = <({String id, String name})>[
    for (final b in regular) (id: b.id, name: b.name),
  ];
  final journalId = await _resolveJournalBoardId(api);
  if (journalId != null && !boards.any((b) => b.id == journalId)) {
    boards.add((id: journalId, name: 'Journal'));
  }
  final out = <TaskItem>[];
  // ignore: avoid_print
  print('[tasks] scanning ${boards.length} boards (incl. journal)');
  for (final b in boards) {
    final notes = await api.notes(b.id);
    // ignore: avoid_print
    print('[tasks] board ${b.name} -> ${notes.length} notes');
    for (final n in notes) {
      try {
        final blob = await cachedNoteBlob(api, n.id);
        if (blob.isEmpty) {
          // ignore: avoid_print
          print('[tasks]   ${n.id.substring(0, 8)} blob empty');
          continue;
        }
        final dek = await JotCrypto.instance.deriveDek(b.id, n.id);
        final pt = await JotCrypto.instance.decrypt(dek, blob);
        final text = utf8.decode(pt);
        final lines = text.split('\n');
        var found = 0;
        for (var i = 0; i < lines.length; i++) {
          final m = _taskRe.firstMatch(lines[i]);
          if (m == null) continue;
          found++;
          out.add(TaskItem(
            noteId: n.id,
            boardId: b.id,
            lineIndex: i,
            text: (m.group(3) ?? '').trim(),
            done: m.group(2)!.toLowerCase() == 'x',
          ));
        }
        // ignore: avoid_print
        print('[tasks]   ${n.id.substring(0, 8)} ${lines.length} lines, $found tasks');
      } catch (e) {
        // ignore: avoid_print
        print('[tasks]   ${n.id.substring(0, 8)} skipped: $e');
        continue;
      }
    }
  }
  // ignore: avoid_print
  print('[tasks] total ${out.length} tasks');
  return out;
});

/// Toggle a single task line inside a note's encrypted blob. Pulls the blob,
/// rewrites the line, re-encrypts and pushes — analogous to the SPA which
/// edits the note text and re-runs encryptNoteOwner.
Future<void> toggleTaskInNote({
  required ApiClient api,
  required String noteId,
  required String boardId,
  required int lineIndex,
}) async {
  final blob = await cachedNoteBlob(api, noteId);
  final dek = await JotCrypto.instance.deriveDek(boardId, noteId);
  final pt = await JotCrypto.instance.decrypt(dek, blob);
  final lines = utf8.decode(pt).split('\n');
  if (lineIndex < 0 || lineIndex >= lines.length) {
    throw RangeError('line index out of range');
  }
  lines[lineIndex] = toggleTaskLine(lines[lineIndex]);
  final newText = lines.join('\n');
  final snippet = lines.firstWhere(
    (l) => l.trim().isNotEmpty,
    orElse: () => newText,
  );
  await api.updateNoteContent(
    noteId: noteId,
    boardId: boardId,
    plaintext: Uint8List.fromList(utf8.encode(newText)),
    snippet: snippet.length > 80 ? snippet.substring(0, 80) : snippet,
  );
}

// ── devices ──────────────────────────────────────────────────────────────────

final devicesProvider = FutureProvider<List<DeviceSummary>>((ref) async {
  final api = await ref.watch(apiClientProvider.future);
  return api.devices();
});
