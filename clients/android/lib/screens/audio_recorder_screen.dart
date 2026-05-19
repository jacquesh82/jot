import 'dart:async';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:path_provider/path_provider.dart';
import 'package:permission_handler/permission_handler.dart';
import 'package:record/record.dart';

import '../state/providers.dart';

/// Écran plein écran d'enregistrement audio. Demande la permission micro,
/// chronomètre, stop → encode l'audio en bytes chiffrés et crée une note
/// `note_type='voice'` puis navigue vers l'éditeur.
class AudioRecorderScreen extends ConsumerStatefulWidget {
  const AudioRecorderScreen({super.key, required this.boardId});
  final String boardId;

  @override
  ConsumerState<AudioRecorderScreen> createState() => _State();
}

class _State extends ConsumerState<AudioRecorderScreen> {
  final _recorder = AudioRecorder();
  Timer? _ticker;
  Duration _elapsed = Duration.zero;
  bool _recording = false;
  bool _paused = false;
  bool _saving = false;
  String? _filePath;
  String? _error;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) => _start());
  }

  @override
  void dispose() {
    _ticker?.cancel();
    _recorder.dispose();
    super.dispose();
  }

  Future<void> _start() async {
    setState(() => _error = null);
    final granted = await Permission.microphone.request().isGranted;
    if (!granted) {
      setState(() => _error =
          'Permission micro refusée. Active-la dans les réglages Android.');
      return;
    }
    try {
      final dir = await getTemporaryDirectory();
      final path =
          '${dir.path}/jot-audio-${DateTime.now().millisecondsSinceEpoch}.m4a';
      await _recorder.start(
        const RecordConfig(
          encoder: AudioEncoder.aacLc,
          bitRate: 96000,
          sampleRate: 44100,
        ),
        path: path,
      );
      _filePath = path;
      _elapsed = Duration.zero;
      _ticker = Timer.periodic(const Duration(seconds: 1), (_) {
        if (!_paused) {
          setState(() => _elapsed = _elapsed + const Duration(seconds: 1));
        }
      });
      setState(() {
        _recording = true;
        _paused = false;
      });
    } catch (e) {
      setState(() => _error = 'Impossible de démarrer : $e');
    }
  }

  Future<void> _togglePause() async {
    if (!_recording) return;
    if (_paused) {
      await _recorder.resume();
    } else {
      await _recorder.pause();
    }
    setState(() => _paused = !_paused);
  }

  Future<void> _cancel() async {
    _ticker?.cancel();
    if (await _recorder.isRecording()) {
      await _recorder.stop();
    }
    if (_filePath != null) {
      final f = File(_filePath!);
      if (await f.exists()) await f.delete();
    }
    if (mounted) Navigator.of(context).pop();
  }

  Future<void> _stopAndSave() async {
    if (_saving) return;
    setState(() => _saving = true);
    try {
      _ticker?.cancel();
      final path = await _recorder.stop();
      if (path == null) throw StateError('Aucun enregistrement à sauver');
      final bytes = await File(path).readAsBytes();
      if (bytes.isEmpty) throw StateError('Enregistrement vide');

      final api = await ref.read(apiClientProvider.future);
      final note = await api.createNote(
        boardId: widget.boardId,
        plaintext: Uint8List.fromList(bytes),
        noteType: 'voice',
        snippet: 'Audio · ${_formatDuration(_elapsed)}',
      );
      // Cleanup local temp file
      try {
        await File(path).delete();
      } catch (_) {}

      ref.invalidate(notesProvider(widget.boardId));
      ref.invalidate(journalNotesProvider);
      if (!context.mounted) return;
      context.pushReplacement('/notes/${note.id}');
    } catch (e) {
      setState(() {
        _saving = false;
        _error = '$e';
      });
    }
  }

  String _formatDuration(Duration d) {
    final m = d.inMinutes.remainder(60).toString().padLeft(2, '0');
    final s = d.inSeconds.remainder(60).toString().padLeft(2, '0');
    final h = d.inHours;
    return h > 0 ? '$h:$m:$s' : '$m:$s';
  }

  @override
  Widget build(BuildContext context) {
    final cs = Theme.of(context).colorScheme;
    return Scaffold(
      appBar: AppBar(
        title: const Text('Note audio'),
        leading: IconButton(
          icon: const Icon(Icons.close),
          onPressed: _cancel,
          tooltip: 'Annuler',
        ),
      ),
      body: SafeArea(
        child: Padding(
          padding: const EdgeInsets.all(32),
          child: Column(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              const Spacer(),
              Container(
                width: 180,
                height: 180,
                decoration: BoxDecoration(
                  shape: BoxShape.circle,
                  color: (_paused
                          ? cs.surfaceContainerHighest
                          : cs.errorContainer)
                      .withValues(alpha: _recording ? 1 : 0.4),
                ),
                child: Icon(
                  _paused ? Icons.pause : Icons.mic,
                  size: 80,
                  color: _paused ? cs.onSurfaceVariant : cs.onErrorContainer,
                ),
              ),
              const SizedBox(height: 32),
              Text(
                _formatDuration(_elapsed),
                style: Theme.of(context).textTheme.displaySmall?.copyWith(
                      fontFeatures: const [FontFeature.tabularFigures()],
                      fontWeight: FontWeight.w600,
                    ),
              ),
              const SizedBox(height: 8),
              Text(
                _error ??
                    (_recording
                        ? (_paused ? 'En pause' : 'Enregistrement…')
                        : 'Prêt'),
                style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                      color: _error != null
                          ? cs.error
                          : cs.onSurfaceVariant,
                    ),
                textAlign: TextAlign.center,
              ),
              const Spacer(),
              if (_recording)
                Row(
                  mainAxisAlignment: MainAxisAlignment.spaceEvenly,
                  children: [
                    IconButton.filledTonal(
                      iconSize: 32,
                      onPressed: _saving ? null : _togglePause,
                      icon: Icon(_paused ? Icons.play_arrow : Icons.pause),
                      tooltip: _paused ? 'Reprendre' : 'Pause',
                    ),
                    FloatingActionButton.large(
                      heroTag: 'stopRec',
                      backgroundColor: cs.error,
                      foregroundColor: cs.onError,
                      onPressed: _saving ? null : _stopAndSave,
                      child: _saving
                          ? const CircularProgressIndicator()
                          : const Icon(Icons.stop, size: 36),
                    ),
                    IconButton.filledTonal(
                      iconSize: 32,
                      onPressed: _saving ? null : _cancel,
                      icon: const Icon(Icons.delete_outline),
                      tooltip: 'Annuler',
                    ),
                  ],
                )
              else if (_error != null)
                FilledButton.icon(
                  onPressed: _start,
                  icon: const Icon(Icons.refresh),
                  label: const Text('Réessayer'),
                ),
            ],
          ),
        ),
      ),
    );
  }
}
