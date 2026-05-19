import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../models/identity.dart';
import '../services/crypto.dart';
import '../state/providers.dart';

Future<void> showShareSheet(
  BuildContext context,
  WidgetRef ref, {
  required String noteId,
  required String boardId,
}) {
  return showModalBottomSheet<void>(
    context: context,
    isScrollControlled: true,
    showDragHandle: true,
    builder: (_) => _ShareSheet(noteId: noteId, boardId: boardId),
  );
}

class _ShareSheet extends ConsumerStatefulWidget {
  const _ShareSheet({required this.noteId, required this.boardId});
  final String noteId;
  final String boardId;
  @override
  ConsumerState<_ShareSheet> createState() => _ShareSheetState();
}

class _ShareSheetState extends ConsumerState<_ShareSheet> {
  final _target = TextEditingController();
  String _permission = 'read';
  bool _busy = false;
  String? _error;
  Future<List<ShareEntry>>? _sharesFuture;

  @override
  void initState() {
    super.initState();
    _refresh();
  }

  void _refresh() {
    setState(() {
      _sharesFuture = ref.read(apiClientProvider.future).then((api) =>
          api.listNoteShares(widget.noteId));
    });
  }

  Future<void> _add() async {
    final target = _target.text.trim();
    if (target.isEmpty) return;
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      final api = await ref.read(apiClientProvider.future);
      final contact = await api.lookupContact(target);
      if (contact == null) {
        throw StateError('Identité « $target » introuvable');
      }
      final pub = contact.publicKeyX25519;
      if (pub == null || pub.isEmpty) {
        throw StateError(
            '« $target » n\'a pas encore enregistré sa clé publique');
      }
      // Make sure our pubkey is on the server so the recipient can derive
      // the wrap key on read (mirror `spa/src/api.ts:shareNote`). Best-effort:
      // registration already uploads it, but linked devices may have skipped.
      try {
        final pubHex = JotCrypto.hex(await JotCrypto.instance.myPublicKey());
        await api.registerPubkey(pubHex);
      } catch (_) {/* swallow */}

      final encDek = await JotCrypto.instance.encryptDekForRecipient(
        boardId: widget.boardId,
        noteId: widget.noteId,
        recipientPubKey: JotCrypto.hexDecode(pub),
      );
      await api.shareNote(
        noteId: widget.noteId,
        target: target,
        encryptedDekForRecipientHex: encDek,
        permission: _permission,
      );
      _target.clear();
      _refresh();
    } catch (e) {
      setState(() => _error = '$e');
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _revoke(String identityId) async {
    setState(() => _busy = true);
    try {
      final api = await ref.read(apiClientProvider.future);
      await api.revokeNoteShare(widget.noteId, identityId);
      _refresh();
    } catch (e) {
      if (mounted) setState(() => _error = '$e');
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: EdgeInsets.only(
        left: 16,
        right: 16,
        top: 8,
        bottom: MediaQuery.of(context).viewInsets.bottom + 16,
      ),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text('Partager la note',
              style: Theme.of(context).textTheme.titleMedium),
          const SizedBox(height: 12),
          TextField(
            controller: _target,
            decoration: const InputDecoration(
              labelText: 'Identité (nom convivial)',
              border: OutlineInputBorder(),
            ),
          ),
          const SizedBox(height: 8),
          Row(
            children: [
              const Text('Permission :'),
              const SizedBox(width: 8),
              DropdownButton<String>(
                value: _permission,
                items: const [
                  DropdownMenuItem(value: 'read', child: Text('Lecture')),
                  DropdownMenuItem(value: 'write', child: Text('Écriture')),
                  DropdownMenuItem(value: 'delete', child: Text('Tout')),
                ],
                onChanged: (v) => setState(() => _permission = v ?? 'read'),
              ),
              const Spacer(),
              FilledButton.icon(
                onPressed: _busy ? null : _add,
                icon: const Icon(Icons.person_add_alt),
                label: const Text('Partager'),
              ),
            ],
          ),
          if (_error != null) ...[
            const SizedBox(height: 8),
            Text(_error!,
                style: TextStyle(
                    color: Theme.of(context).colorScheme.error)),
          ],
          const Divider(height: 24),
          Text('Destinataires actuels',
              style: Theme.of(context).textTheme.titleSmall),
          const SizedBox(height: 8),
          FutureBuilder<List<ShareEntry>>(
            future: _sharesFuture,
            builder: (_, snap) {
              if (snap.connectionState == ConnectionState.waiting) {
                return const Padding(
                  padding: EdgeInsets.all(16),
                  child: Center(child: CircularProgressIndicator()),
                );
              }
              if (snap.hasError) {
                return Padding(
                  padding: const EdgeInsets.all(8),
                  child: Text('Erreur : ${snap.error}'),
                );
              }
              final list = snap.data ?? const [];
              if (list.isEmpty) {
                return const Padding(
                  padding: EdgeInsets.symmetric(vertical: 8),
                  child: Text('Personne pour l\'instant.'),
                );
              }
              return Column(
                children: list
                    .map((s) => ListTile(
                          dense: true,
                          leading: const Icon(Icons.person_outline),
                          title: Text(s.sharedWithName ?? s.sharedWithId),
                          subtitle: Text(s.permission),
                          trailing: IconButton(
                            icon: const Icon(Icons.remove_circle_outline),
                            onPressed:
                                _busy ? null : () => _revoke(s.sharedWithId),
                          ),
                        ))
                    .toList(),
              );
            },
          ),
        ],
      ),
    );
  }
}
