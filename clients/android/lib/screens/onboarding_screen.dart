import 'dart:convert';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

import '../services/crypto.dart';
import '../services/secure_storage.dart';
import '../state/providers.dart';

/// Entry screen — primary path is OAuth "Sign in" via [JotOAuth.login].
///
/// Fallback paths (self-hosted instances without OAuth, or CLI pair users):
/// - 4-digit pairing code (link to existing device).
/// - Legacy registration (invite token / create new identity).
///
/// Mirrors the web SPA `clients/web/src/components/Login.tsx` primary action.
class OnboardingScreen extends ConsumerStatefulWidget {
  const OnboardingScreen({super.key});
  @override
  ConsumerState<OnboardingScreen> createState() => _State();
}

class _State extends ConsumerState<OnboardingScreen> {
  bool _busy = false;
  String? _error;
  bool _showLegacy = false;

  // Legacy / fallback controllers
  final _device = TextEditingController(text: 'Android');
  final _invite = TextEditingController();

  // ── OAuth primary path ─────────────────────────────────────────────────────

  Future<void> _oauthLogin() async {
    setState(() { _busy = true; _error = null; });
    try {
      final api = await ref.read(apiClientProvider.future);
      final oauth = api.oauth;
      if (oauth == null) {
        throw StateError('Server URL not configured — tap "Changer de serveur"');
      }
      final result = await oauth.login();
      if (result == null) {
        // User cancelled the Custom Tab.
        setState(() => _busy = false);
        return;
      }
      await oauth.saveTokens(result);
      // Store the access token in SecureStore so legacy code paths can still
      // read a token if needed (e.g., the link/confirm flow).
      if (result.accessToken != null) {
        await SecureStore.setToken(result.accessToken!);
      }
      ref.read(authStateProvider.notifier).state = AuthState.loggedIn;
      ref.invalidate(boardsProvider);
      if (!mounted) return;
      context.go('/home');
    } catch (e) {
      setState(() => _error = '$e');
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  // ── Legacy registration path (fallback) ────────────────────────────────────

  Future<void> _register() async {
    setState(() { _busy = true; _error = null; });
    try {
      final api = await ref.read(apiClientProvider.future);

      // Generate identity keypair locally — the server never sees the priv key.
      final kp = await JotCrypto.instance.generateIdentityKeyPair();
      final r = await api.register(
        deviceName: _device.text.trim().isEmpty ? 'Android' : _device.text.trim(),
        publicKeyX25519: JotCrypto.hex(kp.pubKey),
        publicKeyEd25519: JotCrypto.hex(kp.pubKey),
        inviteToken: _invite.text.trim().isEmpty ? null : _invite.text.trim(),
      );

      final token = (r['jwt'] ?? r['token']) as String?;
      final identityId = r['identity_id'] as String?;
      if (token == null) throw StateError('server returned no token');

      await SecureStore.setToken(token);
      if (identityId != null) await SecureStore.setIdentityId(identityId);
      await SecureStore.setIdentityPrivKey(base64.encode(kp.privKey));
      JotCrypto.instance.clearCache();

      ref.read(authStateProvider.notifier).state = AuthState.loggedIn;
      ref.invalidate(boardsProvider);
      if (!mounted) return;
      context.go('/home');
    } catch (e) {
      setState(() => _error = '$e');
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  // ── Build ──────────────────────────────────────────────────────────────────

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Bienvenue sur jot')),
      body: SafeArea(
        child: SingleChildScrollView(
          padding: const EdgeInsets.all(24),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              // ── Primary: OAuth Sign in ──────────────────────────────────
              Card(
                child: Padding(
                  padding: const EdgeInsets.all(20),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      Text('Se connecter',
                          style: Theme.of(context).textTheme.titleMedium),
                      const SizedBox(height: 8),
                      Text(
                        'Connectez-vous à votre instance jot via OAuth 2.1.',
                        style: Theme.of(context).textTheme.bodySmall,
                      ),
                      if (_error != null && !_showLegacy) ...[
                        const SizedBox(height: 12),
                        Text(_error!,
                            style: TextStyle(
                                color: Theme.of(context).colorScheme.error,
                                fontSize: 12)),
                      ],
                      const SizedBox(height: 16),
                      FilledButton.icon(
                        onPressed: _busy ? null : _oauthLogin,
                        icon: _busy
                            ? const SizedBox(
                                height: 16,
                                width: 16,
                                child: CircularProgressIndicator(strokeWidth: 2))
                            : const Icon(Icons.login),
                        label: const Text('Se connecter à jot'),
                      ),
                    ],
                  ),
                ),
              ),
              const SizedBox(height: 16),

              // ── Secondary: link with 4-digit code ─────────────────────
              Card(
                child: ListTile(
                  title: const Text('Lier cet appareil'),
                  subtitle: const Text(
                      'Scanner un QR code depuis un autre appareil déjà connecté'),
                  trailing: const Icon(Icons.qr_code_scanner),
                  onTap: () => context.push('/link'),
                ),
              ),

              const SizedBox(height: 8),

              // ── Tertiary: legacy registration (invite / no-OAuth) ──────
              TextButton(
                onPressed: () => setState(() {
                  _showLegacy = !_showLegacy;
                  _error = null;
                }),
                child: Text(_showLegacy
                    ? 'Masquer la connexion legacy'
                    : 'Utiliser la connexion legacy (invite / sans OAuth)'),
              ),

              if (_showLegacy) ...[
                const SizedBox(height: 8),
                Card(
                  child: Padding(
                    padding: const EdgeInsets.all(16),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        Text('Nouveau compte (legacy)',
                            style: Theme.of(context).textTheme.titleSmall),
                        const SizedBox(height: 12),
                        TextField(
                          controller: _device,
                          decoration: const InputDecoration(
                              labelText: 'Nom de cet appareil'),
                        ),
                        const SizedBox(height: 12),
                        TextField(
                          controller: _invite,
                          decoration: const InputDecoration(
                            labelText: "Token d'invitation (optionnel)",
                          ),
                        ),
                        if (_error != null) ...[
                          const SizedBox(height: 12),
                          Text(_error!,
                              style: TextStyle(
                                  color: Theme.of(context).colorScheme.error)),
                        ],
                        const SizedBox(height: 16),
                        FilledButton(
                          onPressed: _busy ? null : _register,
                          child: _busy
                              ? const SizedBox(
                                  height: 18,
                                  width: 18,
                                  child: CircularProgressIndicator(
                                      strokeWidth: 2))
                              : const Text('Créer mon identité'),
                        ),
                      ],
                    ),
                  ),
                ),
              ],

              const SizedBox(height: 16),
              TextButton(
                onPressed: () => context.go('/server'),
                child: const Text('Changer de serveur'),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
