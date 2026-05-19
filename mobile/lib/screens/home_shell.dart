import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

import '../services/connection.dart';
import 'boards_screen.dart';
import 'journal_screen.dart';
import 'search_screen.dart';
import 'tasks_screen.dart';

class HomeShell extends ConsumerStatefulWidget {
  const HomeShell({super.key});
  @override
  ConsumerState<HomeShell> createState() => _State();
}

class _State extends ConsumerState<HomeShell> {
  int _idx = 0;

  static const _tabs = <_Tab>[
    _Tab(
      label: 'Journal',
      icon: Icons.calendar_today_outlined,
      activeIcon: Icons.calendar_today,
      body: JournalScreen(),
    ),
    _Tab(
      label: 'Notes',
      icon: Icons.dashboard_outlined,
      activeIcon: Icons.dashboard,
      body: BoardsScreen(),
    ),
    _Tab(
      label: 'Tâches',
      icon: Icons.check_box_outlined,
      activeIcon: Icons.check_box,
      body: TasksScreen(),
    ),
    _Tab(
      label: 'Graph',
      icon: Icons.search_outlined,
      activeIcon: Icons.search,
      body: SearchScreen(),
    ),
  ];

  @override
  Widget build(BuildContext context) {
    final cs = Theme.of(context).colorScheme;
    final t = _tabs[_idx];

    return Scaffold(
      appBar: AppBar(
        toolbarHeight: 64,
        title: Row(
          children: [
            Container(
              width: 32,
              height: 32,
              decoration: BoxDecoration(
                color: cs.primary,
                borderRadius: BorderRadius.circular(8),
              ),
              alignment: Alignment.center,
              child: Text(
                'j',
                style: TextStyle(
                  color: cs.onPrimary,
                  fontWeight: FontWeight.w800,
                  fontSize: 18,
                  letterSpacing: -0.5,
                ),
              ),
            ),
            const SizedBox(width: 10),
            Text(t.label),
          ],
        ),
        actions: [
          const _ConnectionBadge(),
          _AppBarAction(
            icon: Icons.devices_outlined,
            tooltip: 'Appareils',
            onPressed: () => context.push('/devices'),
          ),
          _AppBarAction(
            icon: Icons.person_outline,
            tooltip: 'Profil',
            onPressed: () => context.push('/profile'),
          ),
          _AppBarAction(
            icon: Icons.settings_outlined,
            tooltip: 'Réglages',
            onPressed: () => context.push('/settings'),
          ),
          const SizedBox(width: 4),
        ],
      ),
      body: SafeArea(
        top: false,
        child: AnimatedSwitcher(
          duration: const Duration(milliseconds: 180),
          switchInCurve: Curves.easeOutCubic,
          child: KeyedSubtree(
            key: ValueKey(_idx),
            child: _tabs[_idx].body,
          ),
        ),
      ),
      bottomNavigationBar: NavigationBar(
        selectedIndex: _idx,
        onDestinationSelected: (i) => setState(() => _idx = i),
        destinations: [
          for (final t in _tabs)
            NavigationDestination(
              icon: Icon(t.icon),
              selectedIcon: Icon(t.activeIcon),
              label: t.label,
            ),
        ],
      ),
    );
  }
}

class _Tab {
  final String label;
  final IconData icon;
  final IconData activeIcon;
  final Widget body;
  const _Tab({
    required this.label,
    required this.icon,
    required this.activeIcon,
    required this.body,
  });
}

/// Badge connexion : pastille colorée + label « En ligne / Hors-ligne ».
/// Tap → ouvre le profil (qui détaille serveur, dernière réponse, etc.).
class _ConnectionBadge extends ConsumerWidget {
  const _ConnectionBadge();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final conn = ref.watch(connectionMonitorProvider);
    final cs = Theme.of(context).colorScheme;
    final (color, label, icon) = switch (conn.state) {
      ConnState.online => (cs.tertiary, 'En ligne', Icons.cloud_done_outlined),
      ConnState.offline => (cs.error, 'Hors-ligne', Icons.cloud_off_outlined),
      ConnState.unknown => (cs.onSurfaceVariant, '…', Icons.cloud_queue_outlined),
    };
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 4),
      child: InkWell(
        borderRadius: BorderRadius.circular(12),
        onTap: () => context.push('/profile'),
        child: Container(
          padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 6),
          decoration: BoxDecoration(
            color: color.withValues(alpha: 0.15),
            borderRadius: BorderRadius.circular(12),
          ),
          child: Row(
            children: [
              Icon(icon, size: 16, color: color),
              const SizedBox(width: 6),
              Text(
                label,
                style: TextStyle(
                  color: color,
                  fontWeight: FontWeight.w600,
                  fontSize: 12,
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _AppBarAction extends StatelessWidget {
  const _AppBarAction({
    required this.icon,
    required this.tooltip,
    required this.onPressed,
  });
  final IconData icon;
  final String tooltip;
  final VoidCallback onPressed;

  @override
  Widget build(BuildContext context) {
    return IconButton(
      icon: Icon(icon),
      tooltip: tooltip,
      onPressed: onPressed,
      visualDensity: VisualDensity.compact,
    );
  }
}
