import 'dart:async';

import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../state/providers.dart' show apiClientProvider;

enum ConnState { unknown, online, offline }

class ConnInfo {
  final ConnState state;
  final DateTime? lastSuccess;
  final String? error;
  const ConnInfo({required this.state, this.lastSuccess, this.error});

  ConnInfo copyWith({ConnState? state, DateTime? lastSuccess, String? error}) =>
      ConnInfo(
        state: state ?? this.state,
        lastSuccess: lastSuccess ?? this.lastSuccess,
        error: error,
      );
}

/// Ping périodique de `/health` du serveur jot. Publie un `ConnInfo` que les
/// écrans peuvent watch pour afficher un badge ou basculer en mode hors-ligne.
class ConnectionMonitor extends StateNotifier<ConnInfo> {
  ConnectionMonitor(this._read)
      : super(const ConnInfo(state: ConnState.unknown)) {
    _start();
  }

  final Ref _read;
  Timer? _timer;

  void _start() {
    _check();
    _timer = Timer.periodic(const Duration(seconds: 20), (_) => _check());
  }

  Future<void> _check() async {
    try {
      final api = await _read.read(apiClientProvider.future);
      await api.health();
      state = ConnInfo(state: ConnState.online, lastSuccess: DateTime.now());
    } catch (e) {
      state = state.copyWith(state: ConnState.offline, error: '$e');
    }
  }

  /// Force une vérification immédiate (utile après changement d'URL serveur).
  Future<void> probe() => _check();

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }
}

final connectionMonitorProvider =
    StateNotifierProvider<ConnectionMonitor, ConnInfo>((ref) {
  return ConnectionMonitor(ref);
});
