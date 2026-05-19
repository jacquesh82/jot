import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:mobile_scanner/mobile_scanner.dart';

import '../models/link_session.dart';
import '../services/secure_storage.dart';
import '../state/providers.dart';

/// Côté receveur du lien : 3 modes d'entrée pour le token.
/// - **QR Code** : scan via mobile_scanner
/// - **URL**     : colle une URL contenant `?token=` / `?invite=`
/// - **Token**   : colle le token brut (CLI)
class LinkScreen extends ConsumerStatefulWidget {
  const LinkScreen({super.key});
  @override
  ConsumerState<LinkScreen> createState() => _State();
}

class _State extends ConsumerState<LinkScreen> with SingleTickerProviderStateMixin {
  late final TabController _tabs;
  final _urlCtrl = TextEditingController();
  final _tokenCtrl = TextEditingController();
  Timer? _poll;
  bool _busy = false;
  String? _status;

  @override
  void initState() {
    super.initState();
    _tabs = TabController(length: 3, vsync: this);
  }

  @override
  void dispose() {
    _tabs.dispose();
    _urlCtrl.dispose();
    _tokenCtrl.dispose();
    _poll?.cancel();
    super.dispose();
  }

  String? _extractToken(String raw) {
    final r = raw.trim();
    if (r.isEmpty) return null;
    final m = RegExp(r'(?:token|invite)=([A-Za-z0-9\-]+)').firstMatch(r);
    if (m != null) return m.group(1);
    // Si c'est juste un UUID/token brut, on le prend tel quel.
    if (RegExp(r'^[A-Za-z0-9\-]+$').hasMatch(r)) return r;
    return null;
  }

  Future<void> _useToken(String token) async {
    setState(() {
      _busy = true;
      _status = 'En attente de confirmation…';
    });
    _poll?.cancel();
    _poll = Timer.periodic(const Duration(seconds: 2), (t) async {
      final api = await ref.read(apiClientProvider.future);
      try {
        final s = await api.linkStatus(token);
        if (s.status == LinkStatus.approved && s.jwt != null) {
          t.cancel();
          await SecureStore.setToken(s.jwt!);
          if (s.deviceId != null) await SecureStore.setIdentityId(s.deviceId!);
          ref.read(authStateProvider.notifier).state = AuthState.loggedIn;
          ref.invalidate(boardsProvider);
          if (!mounted) return;
          context.go('/home');
        } else if (s.status == LinkStatus.denied ||
            s.status == LinkStatus.expired) {
          t.cancel();
          if (!mounted) return;
          setState(() {
            _busy = false;
            _status = 'Lien ${s.status.name}.';
          });
        }
      } catch (e) {
        if (mounted) setState(() => _status = 'Erreur réseau : $e');
      }
    });
  }

  void _submitFromInput(String raw) {
    final t = _extractToken(raw);
    if (t == null) {
      setState(() => _status = 'Format non reconnu — token attendu');
      return;
    }
    _useToken(t);
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(
        title: const Text('Lier cet appareil'),
        bottom: TabBar(
          controller: _tabs,
          tabs: const [
            Tab(icon: Icon(Icons.qr_code_scanner), text: 'QR'),
            Tab(icon: Icon(Icons.link), text: 'URL'),
            Tab(icon: Icon(Icons.tag), text: 'Token'),
          ],
        ),
      ),
      body: SafeArea(
        child: Column(
          children: [
            Expanded(
              child: TabBarView(
                controller: _tabs,
                children: [
                  _QrTab(busy: _busy, onScan: _submitFromInput),
                  _PasteTab(
                    controller: _urlCtrl,
                    label: 'URL contenant ?token=…',
                    hint: 'https://serveur/#/register?token=…',
                    busy: _busy,
                    onSubmit: _submitFromInput,
                  ),
                  _PasteTab(
                    controller: _tokenCtrl,
                    label: 'Token brut (depuis la CLI)',
                    hint: 'UUID v4',
                    busy: _busy,
                    onSubmit: _submitFromInput,
                    monospace: true,
                  ),
                ],
              ),
            ),
            if (_status != null)
              Container(
                width: double.infinity,
                color: Theme.of(context).colorScheme.surfaceContainer,
                padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
                child: Row(
                  children: [
                    if (_busy)
                      const SizedBox(
                        width: 16,
                        height: 16,
                        child: CircularProgressIndicator(strokeWidth: 2),
                      ),
                    if (_busy) const SizedBox(width: 10),
                    Expanded(child: Text(_status!)),
                  ],
                ),
              ),
          ],
        ),
      ),
    );
  }
}

class _QrTab extends StatelessWidget {
  const _QrTab({required this.busy, required this.onScan});
  final bool busy;
  final void Function(String raw) onScan;

  @override
  Widget build(BuildContext context) {
    return MobileScanner(
      onDetect: (capture) {
        if (busy) return;
        final raw = capture.barcodes.firstOrNull?.rawValue;
        if (raw == null || raw.isEmpty) return;
        onScan(raw);
      },
    );
  }
}

class _PasteTab extends StatelessWidget {
  const _PasteTab({
    required this.controller,
    required this.label,
    required this.hint,
    required this.busy,
    required this.onSubmit,
    this.monospace = false,
  });
  final TextEditingController controller;
  final String label;
  final String hint;
  final bool busy;
  final bool monospace;
  final void Function(String raw) onSubmit;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.all(20),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          TextField(
            controller: controller,
            autofocus: false,
            maxLines: monospace ? 3 : 2,
            keyboardType: TextInputType.url,
            style: TextStyle(fontFamily: monospace ? 'monospace' : null),
            decoration: InputDecoration(
              labelText: label,
              hintText: hint,
            ),
          ),
          const SizedBox(height: 16),
          FilledButton.icon(
            icon: const Icon(Icons.link),
            onPressed: busy || controller.text.trim().isEmpty
                ? null
                : () => onSubmit(controller.text),
            label: const Text('Lier maintenant'),
          ),
        ],
      ),
    );
  }
}
