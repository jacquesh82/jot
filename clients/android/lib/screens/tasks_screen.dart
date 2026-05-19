import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

import '../state/providers.dart';
import '../widgets/empty_state.dart';

enum _TaskFilter { all, open, done }

class TasksScreen extends ConsumerStatefulWidget {
  const TasksScreen({super.key});
  @override
  ConsumerState<TasksScreen> createState() => _State();
}

class _State extends ConsumerState<TasksScreen> {
  _TaskFilter _filter = _TaskFilter.open;
  final _searchCtrl = TextEditingController();
  String _query = '';

  @override
  void dispose() {
    _searchCtrl.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final tasks = ref.watch(tasksProvider);
    final cs = Theme.of(context).colorScheme;

    return Scaffold(
      body: Column(
        children: [
          Container(
            padding: const EdgeInsets.fromLTRB(12, 12, 12, 8),
            decoration: BoxDecoration(
              color: cs.surfaceContainerLow,
              border: Border(
                bottom: BorderSide(color: cs.outlineVariant.withValues(alpha: 0.4)),
              ),
            ),
            child: Column(
              children: [
                TextField(
                  controller: _searchCtrl,
                  decoration: const InputDecoration(
                    prefixIcon: Icon(Icons.search),
                    hintText: 'Filtrer les tâches…',
                    isDense: true,
                  ),
                  onChanged: (v) => setState(() => _query = v.trim().toLowerCase()),
                ),
                const SizedBox(height: 10),
                SegmentedButton<_TaskFilter>(
                  segments: const [
                    ButtonSegment(
                      value: _TaskFilter.open,
                      label: Text('À faire'),
                      icon: Icon(Icons.check_box_outline_blank),
                    ),
                    ButtonSegment(
                      value: _TaskFilter.done,
                      label: Text('Faites'),
                      icon: Icon(Icons.check_box),
                    ),
                    ButtonSegment(
                      value: _TaskFilter.all,
                      label: Text('Tout'),
                      icon: Icon(Icons.list_alt_outlined),
                    ),
                  ],
                  selected: {_filter},
                  showSelectedIcon: false,
                  onSelectionChanged: (s) => setState(() => _filter = s.first),
                ),
              ],
            ),
          ),
          Expanded(
            child: RefreshIndicator(
              onRefresh: () async => ref.invalidate(tasksProvider),
              child: tasks.when(
                loading: () => const Center(child: CircularProgressIndicator()),
                error: (e, _) => EmptyState(message: 'Erreur : $e'),
                data: (items) {
                  final filtered = items.where((t) {
                    if (_filter == _TaskFilter.open && t.done) return false;
                    if (_filter == _TaskFilter.done && !t.done) return false;
                    if (_query.isNotEmpty &&
                        !t.text.toLowerCase().contains(_query)) {
                      return false;
                    }
                    return true;
                  }).toList();

                  if (filtered.isEmpty) {
                    final hint = _query.isNotEmpty
                        ? 'Aucune tâche ne correspond à « $_query ».'
                        : items.isEmpty
                            ? 'Aucune tâche. Ajoute une ligne `- [ ]` dans une note.'
                            : _filter == _TaskFilter.open
                                ? 'Tout est fait. Bien joué !'
                                : 'Aucune tâche terminée.';
                    return EmptyState(
                      icon: items.isEmpty
                          ? Icons.check_box_outlined
                          : Icons.search_off,
                      message: hint,
                    );
                  }

                  // Compteurs sous la barre de recherche (info contextuelle).
                  final open = items.where((t) => !t.done).length;
                  final done = items.length - open;

                  return Column(
                    children: [
                      Padding(
                        padding: const EdgeInsets.fromLTRB(16, 8, 16, 0),
                        child: Row(
                          children: [
                            _Pill(text: '$open à faire', color: cs.primaryContainer),
                            const SizedBox(width: 8),
                            _Pill(
                              text: '$done faites',
                              color: cs.secondaryContainer,
                            ),
                            const Spacer(),
                            Text(
                              '${filtered.length}/${items.length}',
                              style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                    color: cs.onSurfaceVariant,
                                  ),
                            ),
                          ],
                        ),
                      ),
                      Expanded(
                        child: ListView.builder(
                          padding: const EdgeInsets.symmetric(vertical: 6),
                          itemCount: filtered.length,
                          itemBuilder: (_, i) {
                            final t = filtered[i];
                            return CheckboxListTile(
                              value: t.done,
                              controlAffinity: ListTileControlAffinity.leading,
                              title: Text(
                                t.text.isEmpty ? '(vide)' : t.text,
                                style: TextStyle(
                                  decoration: t.done
                                      ? TextDecoration.lineThrough
                                      : null,
                                  color: t.done
                                      ? cs.onSurface.withValues(alpha: 0.6)
                                      : cs.onSurface,
                                ),
                              ),
                              subtitle: Text(
                                  '#${t.noteId.substring(0, 8)} · ligne ${t.lineIndex + 1}'),
                              secondary: IconButton(
                                icon: const Icon(Icons.open_in_new),
                                onPressed: () =>
                                    context.push('/notes/${t.noteId}'),
                              ),
                              onChanged: (v) async {
                                if (v == null) return;
                                try {
                                  final api = await ref
                                      .read(apiClientProvider.future);
                                  await toggleTaskInNote(
                                    api: api,
                                    noteId: t.noteId,
                                    boardId: t.boardId,
                                    lineIndex: t.lineIndex,
                                  );
                                  ref.invalidate(tasksProvider);
                                  ref.invalidate(journalNotesProvider);
                                } catch (e) {
                                  if (context.mounted) {
                                    ScaffoldMessenger.of(context).showSnackBar(
                                        SnackBar(content: Text('$e')));
                                  }
                                }
                              },
                            );
                          },
                        ),
                      ),
                    ],
                  );
                },
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _Pill extends StatelessWidget {
  const _Pill({required this.text, required this.color});
  final String text;
  final Color color;
  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
      decoration: BoxDecoration(
        color: color,
        borderRadius: BorderRadius.circular(12),
      ),
      child: Text(
        text,
        style: const TextStyle(fontWeight: FontWeight.w600, fontSize: 12),
      ),
    );
  }
}
