import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

import '../services/connection.dart';
import '../services/crypto.dart';
import '../services/local_cache.dart';
import '../services/secure_storage.dart';
import '../state/providers.dart';

class ProfileScreen extends ConsumerStatefulWidget {
  const ProfileScreen({super.key});
  @override
  ConsumerState<ProfileScreen> createState() => _State();
}

class _State extends ConsumerState<ProfileScreen> {
  final _nameCtrl = TextEditingController();
  String? _serverUrl;
  bool _savingName = false;
  bool _initialized = false;

  @override
  void initState() {
    super.initState();
    _loadServer();
  }

  Future<void> _loadServer() async {
    final url = await SecureStore.serverUrl();
    if (mounted) setState(() => _serverUrl = url);
  }

  @override
  void dispose() {
    _nameCtrl.dispose();
    super.dispose();
  }

  Future<void> _saveName() async {
    final newName = _nameCtrl.text.trim();
    if (newName.isEmpty) return;
    setState(() => _savingName = true);
    try {
      final api = await ref.read(apiClientProvider.future);
      await api.updateIdentity(name: newName);
      ref.invalidate(meProvider);
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(content: Text('Nom mis à jour')),
        );
      }
    } catch (e) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text('Erreur : $e')),
        );
      }
    } finally {
      if (mounted) setState(() => _savingName = false);
    }
  }

  Future<void> _clearCache() async {
    final ok = await showDialog<bool>(
      context: context,
      builder: (_) => AlertDialog(
        title: const Text('Vider le cache local ?'),
        content: const Text(
            'Les données hors-ligne seront effacées. La prochaine ouverture aura besoin du serveur.'),
        actions: [
          TextButton(onPressed: () => Navigator.pop(context, false), child: const Text('Annuler')),
          FilledButton(onPressed: () => Navigator.pop(context, true), child: const Text('Vider')),
        ],
      ),
    );
    if (ok != true) return;
    await LocalCache.instance.clear();
    if (mounted) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(content: Text('Cache vidé')),
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final me = ref.watch(meProvider);
    final conn = ref.watch(connectionMonitorProvider);
    final cs = Theme.of(context).colorScheme;

    return Scaffold(
      appBar: AppBar(
        title: const Text('Profil'),
        actions: [
          IconButton(
            tooltip: 'Re-tester la connexion',
            icon: const Icon(Icons.sync),
            onPressed: () =>
                ref.read(connectionMonitorProvider.notifier).probe(),
          ),
        ],
      ),
      body: me.when(
        loading: () => const Center(child: CircularProgressIndicator()),
        // Affiche profil minimum en hors-ligne (cache si dispo, sinon le serveur fait foi).
        error: (e, _) => _OfflineProfile(error: '$e', serverUrl: _serverUrl, conn: conn),
        data: (id) {
          // Initialise une seule fois le champ nom à la valeur serveur.
          if (!_initialized) {
            _nameCtrl.text = id.name ?? '';
            _initialized = true;
          }
          return ListView(
            padding: const EdgeInsets.all(16),
            children: [
              _ConnectionCard(conn: conn, serverUrl: _serverUrl),
              const SizedBox(height: 12),
              Card(
                child: Padding(
                  padding: const EdgeInsets.all(16),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      Text('Identité', style: Theme.of(context).textTheme.titleSmall),
                      const SizedBox(height: 8),
                      SelectableText(id.id,
                          style: const TextStyle(
                              fontFamily: 'monospace', fontSize: 12)),
                      const SizedBox(height: 16),
                      TextField(
                        controller: _nameCtrl,
                        decoration: const InputDecoration(
                          labelText: 'Nom convivial',
                          helperText:
                              '1 à 40 caractères, unique sur ce serveur',
                        ),
                      ),
                      const SizedBox(height: 8),
                      Align(
                        alignment: Alignment.centerRight,
                        child: FilledButton.icon(
                          onPressed: _savingName ? null : _saveName,
                          icon: _savingName
                              ? const SizedBox(
                                  height: 18,
                                  width: 18,
                                  child: CircularProgressIndicator(
                                      strokeWidth: 2),
                                )
                              : const Icon(Icons.save_outlined),
                          label: const Text('Enregistrer'),
                        ),
                      ),
                    ],
                  ),
                ),
              ),
              const SizedBox(height: 12),
              Card(
                child: Padding(
                  padding: const EdgeInsets.all(16),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      Text('Cache local', style: Theme.of(context).textTheme.titleSmall),
                      const SizedBox(height: 8),
                      Text(
                        'Les notes que tu as ouvertes sont mises en cache pour fonctionner hors-ligne en lecture seule.',
                        style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                              color: cs.onSurfaceVariant,
                            ),
                      ),
                      const SizedBox(height: 8),
                      Align(
                        alignment: Alignment.centerRight,
                        child: OutlinedButton.icon(
                          onPressed: _clearCache,
                          icon: const Icon(Icons.delete_sweep_outlined),
                          label: const Text('Vider le cache'),
                        ),
                      ),
                    ],
                  ),
                ),
              ),
              const SizedBox(height: 16),
              FilledButton.tonalIcon(
                icon: const Icon(Icons.logout),
                onPressed: () async {
                  JotCrypto.instance.clearCache();
                  await SecureStore.setToken(null);
                  ref.read(authStateProvider.notifier).state =
                      AuthState.loggedOut;
                  if (context.mounted) context.go('/onboarding');
                },
                label: const Text('Se déconnecter'),
              ),
            ],
          );
        },
      ),
    );
  }
}

class _ConnectionCard extends StatelessWidget {
  const _ConnectionCard({required this.conn, required this.serverUrl});
  final ConnInfo conn;
  final String? serverUrl;

  @override
  Widget build(BuildContext context) {
    final cs = Theme.of(context).colorScheme;
    final (icon, color, label) = switch (conn.state) {
      ConnState.online => (Icons.cloud_done_outlined, cs.tertiary, 'En ligne'),
      ConnState.offline => (Icons.cloud_off_outlined, cs.error, 'Hors-ligne'),
      ConnState.unknown => (Icons.cloud_queue_outlined, cs.onSurfaceVariant, 'Vérification…'),
    };
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Row(
              children: [
                Icon(icon, color: color, size: 24),
                const SizedBox(width: 10),
                Text(label,
                    style: Theme.of(context).textTheme.titleMedium?.copyWith(
                          fontWeight: FontWeight.w700,
                        )),
              ],
            ),
            const SizedBox(height: 8),
            Text('Serveur', style: Theme.of(context).textTheme.titleSmall),
            const SizedBox(height: 4),
            SelectableText(
              serverUrl ?? '(non configuré)',
              style: const TextStyle(fontFamily: 'monospace', fontSize: 13),
            ),
            if (conn.lastSuccess != null) ...[
              const SizedBox(height: 6),
              Text(
                'Dernière réponse : ${_fmtDate(conn.lastSuccess!)}',
                style: Theme.of(context).textTheme.bodySmall?.copyWith(
                      color: cs.onSurfaceVariant,
                    ),
              ),
            ],
            if (conn.state == ConnState.offline && conn.error != null) ...[
              const SizedBox(height: 6),
              Text(
                conn.error!,
                style: Theme.of(context).textTheme.bodySmall?.copyWith(
                      color: cs.error,
                    ),
                maxLines: 2,
                overflow: TextOverflow.ellipsis,
              ),
            ],
          ],
        ),
      ),
    );
  }
}

String _fmtDate(DateTime d) {
  String two(int v) => v.toString().padLeft(2, '0');
  return '${two(d.hour)}:${two(d.minute)}:${two(d.second)}';
}

class _OfflineProfile extends StatelessWidget {
  const _OfflineProfile(
      {required this.error, required this.serverUrl, required this.conn});
  final String error;
  final String? serverUrl;
  final ConnInfo conn;

  @override
  Widget build(BuildContext context) {
    return ListView(
      padding: const EdgeInsets.all(16),
      children: [
        _ConnectionCard(conn: conn, serverUrl: serverUrl),
        const SizedBox(height: 12),
        Card(
          child: Padding(
            padding: const EdgeInsets.all(16),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text('Impossible de joindre le serveur',
                    style: Theme.of(context).textTheme.titleMedium),
                const SizedBox(height: 6),
                Text(error,
                    style: Theme.of(context).textTheme.bodySmall?.copyWith(
                          color: Theme.of(context).colorScheme.onSurfaceVariant,
                        )),
                const SizedBox(height: 8),
                const Text(
                    'L\'application fonctionne en mode hors-ligne (lecture seule). Reviens ici quand la connexion est revenue pour éditer ton profil.'),
              ],
            ),
          ),
        ),
      ],
    );
  }
}
