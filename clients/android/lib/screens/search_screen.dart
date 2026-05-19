import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

import '../models/board.dart';
import '../state/providers.dart';
import '../widgets/empty_state.dart';

/// Minimal "graph + search" tab: full-text filter over note snippets/titles
/// across every board the device has access to. Tapping a result navigates
/// to the note; from the note view backlinks are reachable via the share
/// sheet / detail screen.
class SearchScreen extends ConsumerStatefulWidget {
  const SearchScreen({super.key});
  @override
  ConsumerState<SearchScreen> createState() => _State();
}

class _State extends ConsumerState<SearchScreen> {
  final _ctrl = TextEditingController();
  String _q = '';

  @override
  Widget build(BuildContext context) {
    final all = ref.watch(allNotesIndexProvider);

    return Scaffold(
      body: Column(
        children: [
          Padding(
            padding: const EdgeInsets.fromLTRB(12, 12, 12, 4),
            child: TextField(
              controller: _ctrl,
              autofocus: false,
              decoration: const InputDecoration(
                prefixIcon: Icon(Icons.search),
                hintText: 'Rechercher dans toutes les notes…',
                border: OutlineInputBorder(),
              ),
              onChanged: (v) => setState(() => _q = v.trim().toLowerCase()),
            ),
          ),
          Expanded(
            child: all.when(
              loading: () => const Center(child: CircularProgressIndicator()),
              error: (e, _) => EmptyState(message: 'Erreur : $e'),
              data: (entries) {
                final filtered = _q.isEmpty
                    ? entries
                    : entries.where((e) =>
                        e.label.toLowerCase().contains(_q) ||
                        e.boardName.toLowerCase().contains(_q)).toList();
                if (filtered.isEmpty) {
                  return EmptyState(
                    icon: Icons.search_off,
                    message: _q.isEmpty
                        ? 'Aucune note indexée.'
                        : 'Pas de correspondance pour « $_q ».',
                  );
                }
                return RefreshIndicator(
                  onRefresh: () async => ref.invalidate(allNotesIndexProvider),
                  child: ListView.separated(
                    padding: const EdgeInsets.all(12),
                    itemCount: filtered.length,
                    separatorBuilder: (_, __) => const SizedBox(height: 8),
                    itemBuilder: (_, i) {
                      final e = filtered[i];
                      return Card(
                        child: ListTile(
                          leading: const Icon(Icons.sticky_note_2_outlined),
                          title: Text(e.label,
                              maxLines: 1, overflow: TextOverflow.ellipsis),
                          subtitle: Text(e.boardName),
                          onTap: () => context.push('/notes/${e.noteId}'),
                        ),
                      );
                    },
                  ),
                );
              },
            ),
          ),
        ],
      ),
    );
  }
}

class NoteIndexEntry {
  final String noteId;
  final String boardId;
  final String boardName;
  final String label;
  const NoteIndexEntry({
    required this.noteId,
    required this.boardId,
    required this.boardName,
    required this.label,
  });
}

final allNotesIndexProvider = FutureProvider<List<NoteIndexEntry>>((ref) async {
  final api = await ref.watch(apiClientProvider.future);
  final boards = await api.boards();
  final out = <NoteIndexEntry>[];
  for (final Board b in boards) {
    final notes = await api.notes(b.id);
    for (final n in notes) {
      out.add(NoteIndexEntry(
        noteId: n.id,
        boardId: b.id,
        boardName: b.name,
        label: n.snippet?.trim().isNotEmpty == true
            ? n.snippet!
            : '#${n.id.substring(0, 8)}',
      ));
    }
  }
  return out;
});
