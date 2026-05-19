import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:qr_flutter/qr_flutter.dart';

import '../models/link_session.dart';
import '../services/secure_storage.dart';
import '../state/providers.dart';

/// Page « émetteur » d'un lien : appelle POST /link/init (auth) — qui crée
/// déjà un device + un JWT côté serveur — puis affiche QR code, URL et
/// commande CLI pour que le nouvel appareil récupère le JWT via /link/status.
class LinkOutScreen extends ConsumerStatefulWidget {
  const LinkOutScreen({super.key});
  @override
  ConsumerState<LinkOutScreen> createState() => _State();
}

class _State extends ConsumerState<LinkOutScreen> {
  LinkSession? _session;
  String? _serverUrl;
  String? _error;
  Timer? _poll;
  bool _confirmed = false;

  @override
  void initState() {
    super.initState();
    _init();
  }

  @override
  void dispose() {
    _poll?.cancel();
    super.dispose();
  }

  bool _refreshing = false;

  Future<void> _init({bool retryOnError = true}) async {
    if (_refreshing) return;
    setState(() {
      _refreshing = true;
      _error = null;
      _confirmed = false;
      // On garde l'ancienne session affichée pendant le refresh : si l'appel
      // échoue, l'utilisateur conserve le QR/URL/code existant et ne perd
      // pas son écran à cause d'un blip réseau.
    });
    try {
      final api = await ref.read(apiClientProvider.future);
      final s = await api.linkInit('Nouvel appareil');
      final url = await SecureStore.serverUrl();
      if (!mounted) return;
      setState(() {
        _session = s;
        _serverUrl = url;
        _refreshing = false;
      });
      _poll?.cancel();
      _poll = Timer.periodic(const Duration(seconds: 5), (_) {
        try {
          ref.invalidate(devicesProvider);
        } catch (_) {}
      });
    } catch (e) {
      if (!mounted) return;
      if (retryOnError) {
        // Un seul retry après 1s — couvre la majorité des blips au réveil.
        await Future.delayed(const Duration(seconds: 1));
        if (!mounted) return;
        setState(() => _refreshing = false);
        return _init(retryOnError: false);
      }
      setState(() {
        _refreshing = false;
        _error = '$e';
      });
    }
  }

  String get _payloadUrl {
    final base = _serverUrl ?? 'http://10.0.2.2:3000';
    final t = _session?.token ?? '';
    return '${base.replaceAll(RegExp(r'/$'), '')}/#/register?token=$t';
  }

  String get _cmdLine {
    final t = _session?.token ?? '';
    return 'jot link $t';
  }

  Future<void> _copy(String text, String label) async {
    await Clipboard.setData(ClipboardData(text: text));
    if (!mounted) return;
    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(content: Text('$label copié')),
    );
  }

  @override
  Widget build(BuildContext context) {
    final cs = Theme.of(context).colorScheme;
    return Scaffold(
      appBar: AppBar(
        title: const Text('Lier un nouvel appareil'),
        actions: [
          IconButton(
            tooltip: 'Régénérer',
            icon: const Icon(Icons.refresh),
            onPressed: _init,
          ),
        ],
      ),
      body: _session == null
          ? (_error != null
              ? _ErrorView(error: _error!, onRetry: _init)
              : const Center(child: CircularProgressIndicator()))
          : ListView(
                  padding: const EdgeInsets.all(20),
                  children: [
                    if (_error != null)
                      Container(
                        margin: const EdgeInsets.only(bottom: 12),
                        padding: const EdgeInsets.all(12),
                        decoration: BoxDecoration(
                          color: cs.errorContainer,
                          borderRadius: BorderRadius.circular(10),
                        ),
                        child: Row(
                          children: [
                            Icon(Icons.cloud_off_outlined,
                                color: cs.onErrorContainer),
                            const SizedBox(width: 10),
                            Expanded(
                              child: Text(
                                'Échec du rafraîchissement : $_error\n'
                                'Le code ci-dessous reste valide jusqu\'à expiration.',
                                style: TextStyle(
                                    color: cs.onErrorContainer, height: 1.3),
                              ),
                            ),
                            TextButton(
                              onPressed: _refreshing ? null : _init,
                              child: Text(_refreshing ? '…' : 'Réessayer'),
                            ),
                          ],
                        ),
                      ),
                    _PairingCode(code: _session!.code ?? '----'),
                    const SizedBox(height: 16),
                    Card(
                      child: Padding(
                        padding: const EdgeInsets.all(16),
                        child: Column(
                          children: [
                            Text('QR Code',
                                style: Theme.of(context).textTheme.titleSmall),
                            const SizedBox(height: 12),
                            Center(
                              child: Container(
                                padding: const EdgeInsets.all(12),
                                decoration: BoxDecoration(
                                  color: Colors.white,
                                  borderRadius: BorderRadius.circular(12),
                                ),
                                child: QrImageView(
                                  data: _payloadUrl,
                                  size: 220,
                                  backgroundColor: Colors.white,
                                  eyeStyle: QrEyeStyle(
                                    eyeShape: QrEyeShape.square,
                                    color: cs.onSurface,
                                  ),
                                  dataModuleStyle: QrDataModuleStyle(
                                    dataModuleShape: QrDataModuleShape.square,
                                    color: cs.onSurface,
                                  ),
                                ),
                              ),
                            ),
                            const SizedBox(height: 8),
                            Text(
                              'Scanne ce code depuis le nouvel appareil.',
                              style: Theme.of(context)
                                  .textTheme
                                  .bodySmall
                                  ?.copyWith(color: cs.onSurfaceVariant),
                              textAlign: TextAlign.center,
                            ),
                          ],
                        ),
                      ),
                    ),
                    const SizedBox(height: 12),
                    _CopyCard(
                      icon: Icons.link,
                      label: 'URL',
                      value: _payloadUrl,
                      onCopy: () => _copy(_payloadUrl, 'URL'),
                    ),
                    const SizedBox(height: 12),
                    _CopyCard(
                      icon: Icons.terminal,
                      label: 'Commande CLI',
                      value: _cmdLine,
                      monospace: true,
                      onCopy: () => _copy(_cmdLine, 'Commande'),
                    ),
                    const SizedBox(height: 12),
                    _CopyCard(
                      icon: Icons.tag,
                      label: 'Token brut',
                      value: _session!.token,
                      monospace: true,
                      onCopy: () => _copy(_session!.token, 'Token'),
                    ),
                    const SizedBox(height: 20),
                    if (_session?.expiresAt != null)
                      Center(
                        child: Text(
                          'Expire : ${_session!.expiresAt}',
                          style: Theme.of(context)
                              .textTheme
                              .bodySmall
                              ?.copyWith(color: cs.onSurfaceVariant),
                        ),
                      ),
                    if (_confirmed) ...[
                      const SizedBox(height: 16),
                      Card(
                        color: cs.tertiaryContainer,
                        child: const Padding(
                          padding: EdgeInsets.all(16),
                          child: Row(
                            children: [
                              Icon(Icons.check_circle_outline),
                              SizedBox(width: 10),
                              Expanded(
                                  child: Text(
                                      'Nouvel appareil détecté dans Appareils.')),
                            ],
                          ),
                        ),
                      ),
                    ],
                  ],
                ),
    );
  }
}

class _PairingCode extends StatelessWidget {
  const _PairingCode({required this.code});
  final String code;

  @override
  Widget build(BuildContext context) {
    final cs = Theme.of(context).colorScheme;
    return Card(
      child: Padding(
        padding: const EdgeInsets.symmetric(vertical: 18, horizontal: 16),
        child: Column(
          children: [
            Text('Code de jumelage',
                style: Theme.of(context).textTheme.titleSmall),
            const SizedBox(height: 6),
            Text(
              code.split('').join(' '),
              style: TextStyle(
                fontSize: 36,
                fontWeight: FontWeight.w800,
                letterSpacing: 6,
                color: cs.primary,
                fontFeatures: const [FontFeature.tabularFigures()],
              ),
            ),
            Text(
              'À saisir manuellement sur l\'autre appareil',
              style: Theme.of(context)
                  .textTheme
                  .bodySmall
                  ?.copyWith(color: cs.onSurfaceVariant),
            ),
          ],
        ),
      ),
    );
  }
}

class _CopyCard extends StatelessWidget {
  const _CopyCard({
    required this.icon,
    required this.label,
    required this.value,
    required this.onCopy,
    this.monospace = false,
  });
  final IconData icon;
  final String label;
  final String value;
  final bool monospace;
  final VoidCallback onCopy;

  @override
  Widget build(BuildContext context) {
    final cs = Theme.of(context).colorScheme;
    return Card(
      child: Padding(
        padding: const EdgeInsets.fromLTRB(16, 12, 8, 12),
        child: Row(
          children: [
            Icon(icon, color: cs.onSurfaceVariant),
            const SizedBox(width: 12),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(label,
                      style: Theme.of(context).textTheme.bodySmall?.copyWith(
                            color: cs.onSurfaceVariant,
                          )),
                  const SizedBox(height: 2),
                  SelectableText(
                    value,
                    style: TextStyle(
                      fontFamily: monospace ? 'monospace' : null,
                      fontSize: monospace ? 12 : 14,
                    ),
                  ),
                ],
              ),
            ),
            IconButton(
              icon: const Icon(Icons.copy_outlined),
              tooltip: 'Copier',
              onPressed: onCopy,
            ),
          ],
        ),
      ),
    );
  }
}

class _ErrorView extends StatelessWidget {
  const _ErrorView({required this.error, required this.onRetry});
  final String error;
  final VoidCallback onRetry;

  @override
  Widget build(BuildContext context) {
    final cs = Theme.of(context).colorScheme;
    return Center(
      child: Padding(
        padding: const EdgeInsets.all(32),
        child: Column(
          mainAxisAlignment: MainAxisAlignment.center,
          children: [
            Icon(Icons.cloud_off_outlined, size: 56, color: cs.error),
            const SizedBox(height: 12),
            Text('Impossible de générer un code',
                style: Theme.of(context).textTheme.titleMedium),
            const SizedBox(height: 6),
            Text(error,
                textAlign: TextAlign.center,
                style: Theme.of(context).textTheme.bodySmall?.copyWith(
                      color: cs.onSurfaceVariant,
                    )),
            const SizedBox(height: 20),
            FilledButton.icon(
              onPressed: onRetry,
              icon: const Icon(Icons.refresh),
              label: const Text('Réessayer'),
            ),
          ],
        ),
      ),
    );
  }
}
