/// JotOAuth — OAuth 2.1 + PKCE login service for the Android app.
///
/// Uses [FlutterAppAuth] to launch a Custom Chrome Tab for the authorization
/// flow. Tokens are persisted in Android Keystore via [FlutterSecureStorage].
///
/// DCR: client_id is registered once via POST /oauth/register and cached
/// in secure storage under key `jot.oauth.client_id`.
///
/// Redirect URI: `dev.jot://oauth/callback` (private-use URI scheme).
/// The AndroidManifest.xml `RedirectUriReceiverActivity` entry is required.
import 'dart:convert';

import 'package:flutter_appauth/flutter_appauth.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:http/http.dart' as http;

class JotOAuth {
  JotOAuth(this.serverUrl);

  final String serverUrl;
  final FlutterAppAuth _appAuth = const FlutterAppAuth();
  final FlutterSecureStorage _storage = const FlutterSecureStorage();

  static const _redirectUri = 'dev.jot://oauth/callback';
  static const _scope =
      'notes:read notes:write boards:read boards:write '
      'tasks:read tasks:write journal:read journal:write '
      'audio:read audio:write link:manage identity:read identity:write '
      'invites:manage shares:manage embeddings:manage export';

  AuthorizationServiceConfiguration get _serviceConfig =>
      AuthorizationServiceConfiguration(
        authorizationEndpoint: '$serverUrl/oauth/authorize',
        tokenEndpoint: '$serverUrl/oauth/token',
      );

  /// Register a public client via DCR and cache the client_id.
  Future<String> _ensureClient() async {
    final cached = await _storage.read(key: 'jot.oauth.client_id');
    if (cached != null && cached.isNotEmpty) return cached;

    final resp = await http.post(
      Uri.parse('$serverUrl/oauth/register'),
      headers: {'Content-Type': 'application/json'},
      body: jsonEncode({
        'client_name': 'jot android',
        'redirect_uris': [_redirectUri],
        'token_endpoint_auth_method': 'none',
      }),
    );
    if (resp.statusCode != 200 && resp.statusCode != 201) {
      throw Exception('DCR failed: ${resp.statusCode} ${resp.body}');
    }
    final json = jsonDecode(resp.body) as Map<String, dynamic>;
    final clientId = json['client_id'] as String;
    await _storage.write(key: 'jot.oauth.client_id', value: clientId);
    return clientId;
  }

  /// Start the OAuth Auth Code + PKCE flow via Custom Chrome Tab.
  /// Returns the token response on success, null if the user cancelled.
  Future<AuthorizationTokenResponse?> login() async {
    final clientId = await _ensureClient();
    return _appAuth.authorizeAndExchangeCode(
      AuthorizationTokenRequest(
        clientId,
        _redirectUri,
        serviceConfiguration: _serviceConfig,
        scopes: _scope.split(' '),
        promptValues: const ['consent'],
        allowInsecureConnections: true, // allow http for local/dev server
      ),
    );
  }

  /// Persist tokens returned by [login] or [ensureFresh] to secure storage.
  Future<void> saveTokens(AuthorizationTokenResponse t) async {
    await _storage.write(key: 'jot.access', value: t.accessToken);
    await _storage.write(key: 'jot.refresh', value: t.refreshToken);
    final exp = t.accessTokenExpirationDateTime?.toIso8601String();
    if (exp != null) await _storage.write(key: 'jot.exp', value: exp);
  }

  /// Return a valid access token, refreshing if it is within 30 s of expiry.
  Future<String> ensureFresh() async {
    final access = await _storage.read(key: 'jot.access');
    final expStr = await _storage.read(key: 'jot.exp');
    if (access != null && expStr != null) {
      final expiresAt = DateTime.tryParse(expStr);
      if (expiresAt != null &&
          expiresAt.isAfter(DateTime.now().add(const Duration(seconds: 30)))) {
        return access;
      }
    }
    return _refresh();
  }

  Future<String> _refresh() async {
    final refresh = await _storage.read(key: 'jot.refresh');
    if (refresh == null) throw Exception('no refresh token — please log in again');
    final clientId = await _ensureClient();
    final r = await _appAuth.token(TokenRequest(
      clientId,
      _redirectUri,
      serviceConfiguration: _serviceConfig,
      refreshToken: refresh,
      grantType: 'refresh_token',
      allowInsecureConnections: true,
    ));
    if (r == null) throw Exception('token refresh returned null');
    await _storage.write(key: 'jot.access', value: r.accessToken);
    await _storage.write(
        key: 'jot.refresh', value: r.refreshToken ?? refresh);
    final exp = r.accessTokenExpirationDateTime?.toIso8601String();
    if (exp != null) await _storage.write(key: 'jot.exp', value: exp);
    return r.accessToken ?? (throw Exception('refresh returned no access token'));
  }

  /// Clear all stored OAuth tokens (logout or re-login).
  Future<void> clearTokens() async {
    await _storage.delete(key: 'jot.access');
    await _storage.delete(key: 'jot.refresh');
    await _storage.delete(key: 'jot.exp');
    await _storage.delete(key: 'jot.oauth.client_id');
  }
}
