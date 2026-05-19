import 'dart:typed_data';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

import '../models/note.dart';
import '../state/providers.dart';
import '../widgets/empty_state.dart';

class NotesScreen extends ConsumerWidget {
  const NotesScreen({super.key, required this.boardId});
  final String boardId;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final notes = ref.watch(notesProvider(boardId));

    return Scaffold(
      appBar: AppBar(title: const Text('Notes')),
      body: RefreshIndicator(
        onRefresh: () async => ref.invalidate(notesProvider(boardId)),
        child: notes.when(
          loading: () => const Center(child: CircularProgressIndicator()),
          error: (e, _) => EmptyState(message: 'Erreur : $e'),
          data: (list) {
            if (list.isEmpty) {
              return const EmptyState(
                icon: Icons.sticky_note_2_outlined,
                message: 'Aucune note. Touche + pour en créer une.',
              );
            }
            return ListView.separated(
              padding: const EdgeInsets.fromLTRB(14, 14, 14, 96),
              itemCount: list.length,
              separatorBuilder: (_, __) => const SizedBox(height: 10),
              itemBuilder: (_, i) => _NoteTile(list[i]),
            );
          },
        ),
      ),
      floatingActionButton: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.end,
        children: [
          FloatingActionButton.small(
            heroTag: 'audio-fab',
            onPressed: () => context.push('/audio/$boardId'),
            tooltip: 'Note audio',
            child: const Icon(Icons.mic),
          ),
          const SizedBox(height: 12),
          FloatingActionButton(
            heroTag: 'text-fab',
            onPressed: () => _quickAdd(context, ref),
            tooltip: 'Note texte',
            child: const Icon(Icons.add),
          ),
        ],
      ),
    );
  }

  Future<void> _quickAdd(BuildContext context, WidgetRef ref) async {
    // Crée une note vide côté serveur puis ouvre l'éditeur plein écran.
    // Plus de popup intermédiaire — saisie titre/corps dans l'éditeur unifié.
    try {
      final api = await ref.read(apiClientProvider.future);
      final note = await api.createNote(
        boardId: boardId,
        plaintext: Uint8List(0),
      );
      ref.invalidate(notesProvider(boardId));
      if (!context.mounted) return;
      context.push('/notes/${note.id}');
    } catch (e) {
      if (context.mounted) {
        ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text('$e')));
      }
    }
  }
}

class _NoteTile extends StatelessWidget {
  const _NoteTile(this.note);
  final Note note;

  @override
  Widget build(BuildContext context) {
    final cs = Theme.of(context).colorScheme;
    final title = note.titleB64 != null
        ? '[chiffré]'
        : (note.snippet?.trim().isNotEmpty == true
            ? note.snippet!
            : '#${note.id.substring(0, 8)}');
    final icon = switch (note.noteType) {
      'voice' => Icons.mic_outlined,
      'image' => Icons.image_outlined,
      _ => Icons.sticky_note_2_outlined,
    };
    return Material(
      color: cs.surfaceContainerLow,
      borderRadius: BorderRadius.circular(16),
      child: InkWell(
        borderRadius: BorderRadius.circular(16),
        onTap: () => context.push('/notes/${note.id}'),
        child: Padding(
          padding: const EdgeInsets.all(14),
          child: Row(
            children: [
              Container(
                width: 40,
                height: 40,
                decoration: BoxDecoration(
                  color: cs.primaryContainer.withValues(alpha: 0.55),
                  borderRadius: BorderRadius.circular(10),
                ),
                alignment: Alignment.center,
                child: Icon(icon, color: cs.onPrimaryContainer, size: 22),
              ),
              const SizedBox(width: 14),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      title,
                      style: Theme.of(context).textTheme.titleMedium,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                    const SizedBox(height: 2),
                    Text(
                      '#${note.id.substring(0, 8)}',
                      style: Theme.of(context).textTheme.bodySmall?.copyWith(
                            color: cs.onSurfaceVariant,
                          ),
                    ),
                  ],
                ),
              ),
              if (note.shared)
                Padding(
                  padding: const EdgeInsets.only(right: 6),
                  child: Icon(Icons.people_outline,
                      color: cs.onSurfaceVariant, size: 20),
                ),
              Icon(Icons.chevron_right, color: cs.onSurfaceVariant),
            ],
          ),
        ),
      ),
    );
  }
}

// _QuickAddDialog supprimé : la création de note passe directement par
// l'éditeur plein écran (titre + toolbar + corps).
