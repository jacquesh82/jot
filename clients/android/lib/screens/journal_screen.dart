import 'package:flutter/material.dart';
import 'package:flutter_markdown/flutter_markdown.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:intl/intl.dart';
import 'package:markdown/markdown.dart' as md;

import '../state/providers.dart';
import '../widgets/empty_state.dart';

/// Vue jour-par-jour : affiche les entrées du jour sélectionné, prev/next pour
/// naviguer, calendrier pour sauter. La liste globale n'est plus surfacée —
/// la sélection de date filtre via [journalEntriesForDateProvider].
class JournalScreen extends ConsumerStatefulWidget {
  const JournalScreen({super.key});
  @override
  ConsumerState<JournalScreen> createState() => _State();
}

class _State extends ConsumerState<JournalScreen> {
  DateTime _selected = DateTime(
    DateTime.now().year,
    DateTime.now().month,
    DateTime.now().day,
  );

  String _iso(DateTime d) =>
      '${d.year.toString().padLeft(4, '0')}-'
      '${d.month.toString().padLeft(2, '0')}-'
      '${d.day.toString().padLeft(2, '0')}';

  String _humanLabel(DateTime d) {
    final today = DateTime.now();
    final yesterday = today.subtract(const Duration(days: 1));
    if (_iso(d) == _iso(today)) return 'Aujourd\'hui';
    if (_iso(d) == _iso(yesterday)) return 'Hier';
    return DateFormat('EEEE d MMMM yyyy', 'fr_FR').format(d);
  }

  @override
  Widget build(BuildContext context) {
    final iso = _iso(_selected);
    final entries = ref.watch(journalEntriesForDateProvider(iso));
    final cs = Theme.of(context).colorScheme;

    return Scaffold(
      body: Column(
        children: [
          // Day strip : prev | jour sélectionné | next + calendrier
          Container(
            padding: const EdgeInsets.fromLTRB(8, 10, 8, 8),
            decoration: BoxDecoration(
              color: cs.surfaceContainerLow,
              border: Border(
                bottom: BorderSide(color: cs.outlineVariant.withValues(alpha: 0.4)),
              ),
            ),
            child: Row(
              children: [
                IconButton.filledTonal(
                  tooltip: 'Jour précédent',
                  icon: const Icon(Icons.chevron_left),
                  onPressed: () => setState(
                      () => _selected = _selected.subtract(const Duration(days: 1))),
                ),
                Expanded(
                  child: Center(
                    child: Column(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Text(
                          _humanLabel(_selected),
                          style: Theme.of(context).textTheme.titleMedium?.copyWith(
                                fontWeight: FontWeight.w700,
                              ),
                          textAlign: TextAlign.center,
                        ),
                        Text(
                          iso,
                          style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                color: cs.onSurfaceVariant,
                              ),
                        ),
                      ],
                    ),
                  ),
                ),
                IconButton.filledTonal(
                  tooltip: 'Jour suivant',
                  icon: const Icon(Icons.chevron_right),
                  onPressed: () => setState(
                      () => _selected = _selected.add(const Duration(days: 1))),
                ),
                IconButton(
                  tooltip: 'Calendrier',
                  icon: const Icon(Icons.calendar_month),
                  onPressed: _pickDate,
                ),
              ],
            ),
          ),
          Expanded(
            child: RefreshIndicator(
              onRefresh: () async => ref.invalidate(journalNotesProvider),
              child: entries.when(
                loading: () => const Center(child: CircularProgressIndicator()),
                error: (e, _) => EmptyState(message: 'Erreur : $e'),
                data: (list) {
                  if (list.isEmpty) {
                    return _EmptyDay(
                      date: iso,
                      onCreate: () => _openFor(_selected),
                    );
                  }
                  return ListView.separated(
                    padding: const EdgeInsets.all(12),
                    itemCount: list.length,
                    separatorBuilder: (_, __) => const SizedBox(height: 12),
                    itemBuilder: (_, i) => _JournalCard(
                      key: ValueKey(list[i].noteId),
                      entry: list[i],
                      onDelete: () => _delete(list[i]),
                    ),
                  );
                },
              ),
            ),
          ),
        ],
      ),
    );
  }

  Future<void> _pickDate() async {
    final now = DateTime.now();
    final picked = await showDatePicker(
      context: context,
      initialDate: _selected,
      firstDate: DateTime(now.year - 5),
      lastDate: DateTime(now.year + 1, 12, 31),
      helpText: 'Choisir un jour',
    );
    if (picked == null) return;
    setState(() => _selected = DateTime(picked.year, picked.month, picked.day));
  }

  Future<void> _openFor(DateTime d) async {
    try {
      final api = await ref.read(apiClientProvider.future);
      final r = await api.openJournal(_iso(d));
      ref.invalidate(journalNotesProvider);
      if (!context.mounted) return;
      context.push('/notes/${r['note_id']}');
    } catch (e) {
      if (context.mounted) {
        ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text('$e')));
      }
    }
  }

  Future<void> _delete(JournalEntry e) async {
    try {
      final api = await ref.read(apiClientProvider.future);
      await api.deleteNote(e.noteId);
      ref.invalidate(journalNotesProvider);
      if (context.mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(content: Text('Entrée supprimée')),
        );
      }
    } catch (err) {
      if (context.mounted) {
        ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text('$err')));
      }
    }
  }
}

class _EmptyDay extends StatelessWidget {
  const _EmptyDay({required this.date, required this.onCreate});
  final String date;
  final VoidCallback onCreate;

  @override
  Widget build(BuildContext context) {
    return ListView(
      physics: const AlwaysScrollableScrollPhysics(),
      children: [
        SizedBox(
          height: MediaQuery.of(context).size.height * 0.4,
          child: Center(
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 32),
              child: Column(
                mainAxisAlignment: MainAxisAlignment.center,
                children: [
                  Container(
                    width: 88,
                    height: 88,
                    decoration: BoxDecoration(
                      shape: BoxShape.circle,
                      color: Theme.of(context)
                          .colorScheme
                          .primaryContainer
                          .withValues(alpha: 0.4),
                    ),
                    child: Icon(
                      Icons.event_busy_outlined,
                      size: 40,
                      color: Theme.of(context).colorScheme.onPrimaryContainer,
                    ),
                  ),
                  const SizedBox(height: 20),
                  Text(
                    'Pas d\'entrée pour ce jour',
                    style: Theme.of(context).textTheme.titleLarge,
                    textAlign: TextAlign.center,
                  ),
                  const SizedBox(height: 6),
                  Text(
                    date,
                    style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                          color: Theme.of(context).colorScheme.onSurfaceVariant,
                        ),
                  ),
                  const SizedBox(height: 20),
                  FilledButton.icon(
                    icon: const Icon(Icons.add),
                    label: const Text('Créer une entrée'),
                    onPressed: onCreate,
                  ),
                ],
              ),
            ),
          ),
        ),
      ],
    );
  }
}

class _JournalCard extends StatelessWidget {
  const _JournalCard({
    super.key,
    required this.entry,
    required this.onDelete,
  });
  final JournalEntry entry;
  final VoidCallback onDelete;

  Future<bool> _confirmDelete(BuildContext context) async {
    final ok = await showDialog<bool>(
      context: context,
      builder: (_) => AlertDialog(
        title: const Text('Supprimer l\'entrée ?'),
        content: const Text('Cette entrée de journal sera définitivement supprimée.'),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context, false),
            child: const Text('Annuler'),
          ),
          FilledButton(
            style: FilledButton.styleFrom(
              backgroundColor: Theme.of(context).colorScheme.error,
              foregroundColor: Theme.of(context).colorScheme.onError,
            ),
            onPressed: () => Navigator.pop(context, true),
            child: const Text('Supprimer'),
          ),
        ],
      ),
    );
    return ok ?? false;
  }

  @override
  Widget build(BuildContext context) {
    final cs = Theme.of(context).colorScheme;
    final body = entry.content;
    return Dismissible(
      key: ValueKey('dismiss-${entry.noteId}'),
      direction: DismissDirection.endToStart,
      background: Container(
        alignment: Alignment.centerRight,
        padding: const EdgeInsets.symmetric(horizontal: 24),
        decoration: BoxDecoration(
          color: cs.errorContainer,
          borderRadius: BorderRadius.circular(16),
        ),
        child: Icon(Icons.delete_outline, color: cs.onErrorContainer),
      ),
      confirmDismiss: (_) => _confirmDelete(context),
      onDismissed: (_) => onDelete(),
      child: Card(
        clipBehavior: Clip.antiAlias,
        child: InkWell(
          onTap: () => context.push('/notes/${entry.noteId}'),
          child: Padding(
            padding: const EdgeInsets.all(14),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Row(
                  children: [
                    Icon(Icons.event_note_outlined, color: cs.primary),
                    const SizedBox(width: 8),
                    Expanded(
                      child: Text(
                        entry.label,
                        style: Theme.of(context).textTheme.titleMedium,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                      ),
                    ),
                    if (body != null)
                      Icon(Icons.edit_outlined,
                          size: 18, color: cs.onSurfaceVariant),
                  ],
                ),
                const SizedBox(height: 8),
                if (body == null)
                  _BrokenEntry(onDelete: () async {
                    if (await _confirmDelete(context)) onDelete();
                  })
                else if (body.trim().isEmpty)
                  Text(
                    '(entrée vide — tape pour écrire)',
                    style: TextStyle(
                      fontStyle: FontStyle.italic,
                      color: cs.onSurfaceVariant,
                    ),
                  )
                else
                  MarkdownBody(
                    data: body,
                    softLineBreak: true,
                    extensionSet: md.ExtensionSet.gitHubFlavored,
                    shrinkWrap: true,
                    onTapLink: (_, __, ___) =>
                        context.push('/notes/${entry.noteId}'),
                  ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _BrokenEntry extends StatelessWidget {
  const _BrokenEntry({required this.onDelete});
  final VoidCallback onDelete;

  @override
  Widget build(BuildContext context) {
    final cs = Theme.of(context).colorScheme;
    return Container(
      padding: const EdgeInsets.all(12),
      decoration: BoxDecoration(
        color: cs.errorContainer.withValues(alpha: 0.6),
        borderRadius: BorderRadius.circular(10),
      ),
      child: Row(
        children: [
          Icon(Icons.lock_outline, color: cs.onErrorContainer, size: 20),
          const SizedBox(width: 10),
          Expanded(
            child: Text(
              'Entrée illisible (chiffrée avec une ancienne clé)',
              style: TextStyle(color: cs.onErrorContainer, height: 1.3),
            ),
          ),
          TextButton.icon(
            onPressed: onDelete,
            icon: const Icon(Icons.delete_outline, size: 18),
            label: const Text('Supprimer'),
            style: TextButton.styleFrom(foregroundColor: cs.error),
          ),
        ],
      ),
    );
  }
}
