import 'dart:async';
import 'dart:convert';
import 'dart:typed_data';

import 'package:audioplayers/audioplayers.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_markdown/flutter_markdown.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:markdown/markdown.dart' as md;

import '../services/crypto.dart';
import '../state/providers.dart';
import 'search_screen.dart' show allNotesIndexProvider;
import 'share_sheet.dart';

class NoteScreen extends ConsumerStatefulWidget {
  const NoteScreen({super.key, required this.noteId});
  final String noteId;

  @override
  ConsumerState<NoteScreen> createState() => _State();
}

class _State extends ConsumerState<NoteScreen> {
  final _ctrl = TextEditingController();
  final _titleCtrl = TextEditingController();
  final _focus = FocusNode();
  String? _error;
  bool _loading = true;
  bool _saving = false;
  bool _dirty = false;
  bool _decryptFailed = false;
  bool _preview = false;
  String? _boardId;
  String _original = ''; // titre + corps recombinés au format markdown
  String _noteType = 'text';
  Uint8List? _audioBytes;

  @override
  void initState() {
    super.initState();
    _ctrl.addListener(_recomputeDirty);
    _titleCtrl.addListener(_recomputeDirty);
    _load();
  }

  @override
  void dispose() {
    _ctrl.dispose();
    _titleCtrl.dispose();
    _focus.dispose();
    super.dispose();
  }

  void _recomputeDirty() {
    final d = _composeText() != _original;
    if (d != _dirty) setState(() => _dirty = d);
  }

  /// Combine titre + corps en markdown unique pour stockage. Le titre est
  /// matérialisé par une ligne `# Titre` en tête ; vide → pas de heading.
  String _composeText() {
    final title = _titleCtrl.text.trim();
    final body = _ctrl.text;
    if (title.isEmpty) return body;
    return '# $title\n\n$body';
  }

  /// Inverse de [_composeText] : extrait un titre H1 éventuel de la première
  /// ligne non vide et renvoie (titre, reste). Ne consomme PAS les autres
  /// lignes ; les sous-titres `##` restent dans le corps.
  static (String title, String body) _splitTitle(String raw) {
    final lines = raw.split('\n');
    var firstNonEmpty = -1;
    for (var i = 0; i < lines.length; i++) {
      if (lines[i].trim().isNotEmpty) {
        firstNonEmpty = i;
        break;
      }
    }
    if (firstNonEmpty < 0) return ('', raw);
    final m = RegExp(r'^#\s+(.+)$').firstMatch(lines[firstNonEmpty].trim());
    if (m == null) return ('', raw);
    final title = m.group(1)!.trim();
    final after = lines.sublist(firstNonEmpty + 1);
    // Supprime une ligne vide directement après le titre pour ne pas accumuler
    // les blancs à chaque sauvegarde.
    if (after.isNotEmpty && after.first.trim().isEmpty) after.removeAt(0);
    return (title, after.join('\n'));
  }

  Future<void> _load() async {
    setState(() {
      _loading = true;
      _error = null;
      _decryptFailed = false;
    });
    try {
      final api = await ref.read(apiClientProvider.future);
      final meta = await api.note(widget.noteId);
      final blob = await cachedNoteBlob(api, widget.noteId);

      // Notes audio : on garde les bytes déchiffrés pour le player et on saute
      // tout le traitement texte/markdown.
      if (meta.noteType == 'voice') {
        Uint8List? audio;
        var decryptFailed = false;
        try {
          final dek = await JotCrypto.instance.deriveDek(meta.boardId, meta.id);
          audio = await JotCrypto.instance.decrypt(dek, blob);
        } catch (_) {
          decryptFailed = true;
        }
        if (!mounted) return;
        setState(() {
          _noteType = 'voice';
          _audioBytes = audio;
          _boardId = meta.boardId;
          _loading = false;
          _decryptFailed = decryptFailed;
          _dirty = false;
        });
        return;
      }

      String text;
      var decryptFailed = false;
      try {
        final dek = await JotCrypto.instance.deriveDekFromBek(
          await JotCrypto.instance.deriveBek(meta.boardId),
          meta.id,
        );
        final pt = await JotCrypto.instance.decrypt(dek, blob);
        text = utf8.decode(pt);
      } catch (_) {
        // Either legacy plaintext blob or wrong key — fall back to raw UTF-8,
        // then to a marker so the editor stays usable instead of crashing.
        try {
          text = utf8.decode(blob);
        } catch (_) {
          text = '';
          decryptFailed = true;
        }
      }

      if (!mounted) return;
      final (title, body) = _splitTitle(text);
      setState(() {
        _noteType = 'text';
        _original = text;
        _titleCtrl.text = title;
        _ctrl.text = body;
        _boardId = meta.boardId;
        _loading = false;
        _decryptFailed = decryptFailed;
        _dirty = false;
      });
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _error = '$e';
        _loading = false;
      });
    }
  }

  Future<void> _save() async {
    if (_boardId == null || _saving) return;
    setState(() => _saving = true);
    try {
      final api = await ref.read(apiClientProvider.future);
      final text = _composeText();
      // Snippet = titre si présent, sinon 1re ligne non vide du corps.
      final title = _titleCtrl.text.trim();
      final fallback = _ctrl.text.split('\n').firstWhere(
            (l) => l.trim().isNotEmpty,
            orElse: () => _ctrl.text,
          );
      final snippet = title.isNotEmpty ? title : fallback;
      await api.updateNoteContent(
        noteId: widget.noteId,
        boardId: _boardId!,
        plaintext: Uint8List.fromList(utf8.encode(text)),
        snippet: snippet.length > 80 ? snippet.substring(0, 80) : snippet,
      );
      setState(() {
        _original = text;
        _dirty = false;
      });
      // Rafraîchit les listes qui montrent un snippet/titre dérivé du blob :
      // Journal (titre dérivé du markdown), Tâches (lignes `- [ ]`), liste de
      // notes du board (snippet renvoyé par le serveur).
      ref.invalidate(journalNotesProvider);
      ref.invalidate(tasksProvider);
      ref.invalidate(allNotesIndexProvider);
      if (_boardId != null) ref.invalidate(notesProvider(_boardId!));
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(content: Text('Enregistré')),
        );
      }
    } catch (e) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text('Erreur : $e')),
        );
      }
    } finally {
      if (mounted) setState(() => _saving = false);
    }
  }

  void _insertPrefix(String prefix, {bool newline = true}) {
    final sel = _ctrl.selection;
    final text = _ctrl.text;
    int caret = sel.baseOffset < 0 ? text.length : sel.baseOffset;
    // Snap to the start of the current line so the prefix attaches there.
    int lineStart = text.lastIndexOf('\n', caret - 1) + 1;
    final before = text.substring(0, lineStart);
    final after = text.substring(lineStart);
    final insert = newline && before.isNotEmpty && !before.endsWith('\n')
        ? '\n$prefix'
        : prefix;
    _ctrl.value = TextEditingValue(
      text: '$before$insert$after',
      selection: TextSelection.collapsed(offset: lineStart + insert.length),
    );
    _focus.requestFocus();
  }

  /// Body layout: portrait → toolbar verticale à droite ; paysage → toolbar
  /// horizontale en bas. La bannière "chiffré" reste pleine largeur en haut.
  /// Pour les notes voice, on remplace l'éditeur par un player audio.
  Widget _buildBody(BuildContext context) {
    if (_noteType == 'voice') {
      return Column(
        children: [
          if (_decryptFailed)
            Container(
              width: double.infinity,
              color: Theme.of(context).colorScheme.errorContainer,
              padding: const EdgeInsets.all(8),
              child: const Text(
                  'audio chiffré — clé inaccessible sur cet appareil'),
            ),
          Expanded(
            child: _audioBytes == null
                ? const Center(child: Text('(audio indisponible)'))
                : _AudioPlayerView(bytes: _audioBytes!),
          ),
        ],
      );
    }

    final portrait = MediaQuery.of(context).orientation == Orientation.portrait;
    final editor = _preview
        ? _MarkdownPreview(
            text: _ctrl.text,
            onToggleLine: _toggleLineFromPreview,
          )
        : Padding(
            padding: const EdgeInsets.fromLTRB(12, 12, 12, 0),
            child: TextField(
              controller: _ctrl,
              focusNode: _focus,
              autofocus: false,
              maxLines: null,
              expands: true,
              keyboardType: TextInputType.multiline,
              textAlignVertical: TextAlignVertical.top,
              decoration: const InputDecoration(
                border: InputBorder.none,
                hintText: 'Écris ta note…',
              ),
              style: const TextStyle(fontSize: 16, height: 1.4),
            ),
          );

    final banner = _decryptFailed
        ? Container(
            width: double.infinity,
            color: Theme.of(context).colorScheme.errorContainer,
            padding: const EdgeInsets.all(8),
            child: const Text(
              'chiffré — clé inaccessible sur cet appareil',
            ),
          )
        : const SizedBox.shrink();

    final toolbar = _preview
        ? null
        : _BlockToolbar(
            axis: portrait ? Axis.vertical : Axis.horizontal,
            onInsertPrefix: _insertPrefix,
            onWrap: _wrapSelection,
          );

    if (portrait) {
      // Portrait : éditeur prend la largeur restante, toolbar verticale collée
      // à droite (occupe peu d'espace horizontal mais préserve la zone d'écriture).
      return Column(
        children: [
          banner,
          Expanded(
            child: Row(
              children: [
                Expanded(child: editor),
                if (toolbar != null) toolbar,
              ],
            ),
          ),
        ],
      );
    }
    // Paysage : toolbar horizontale au-dessus du clavier — comme avant.
    return Column(
      children: [
        banner,
        Expanded(child: editor),
        if (toolbar != null) toolbar,
      ],
    );
  }

  Future<void> _toggleLineFromPreview(int lineIndex) async {
    final lines = _ctrl.text.split('\n');
    if (lineIndex < 0 || lineIndex >= lines.length) return;
    lines[lineIndex] = toggleTaskLine(lines[lineIndex]);
    final newText = lines.join('\n');
    setState(() {
      _ctrl.text = newText;
      _dirty = newText != _original;
    });
    // Auto-save when toggling from the preview so the user doesn't have to
    // remember to press Save before switching tabs / closing the note.
    if (_boardId != null) await _save();
  }

  void _wrapSelection(String left, String right) {
    final sel = _ctrl.selection;
    final text = _ctrl.text;
    if (!sel.isValid) return;
    final s = sel.start;
    final e = sel.end;
    final middle = text.substring(s, e);
    final newText = text.replaceRange(s, e, '$left$middle$right');
    _ctrl.value = TextEditingValue(
      text: newText,
      selection: TextSelection.collapsed(offset: s + left.length + middle.length + right.length),
    );
    _focus.requestFocus();
  }

  @override
  Widget build(BuildContext context) {
    return PopScope(
      canPop: !_dirty,
      onPopInvokedWithResult: (didPop, _) async {
        if (didPop || !_dirty) return;
        final stay = await showDialog<bool>(
          context: context,
          builder: (_) => AlertDialog(
            title: const Text('Quitter sans enregistrer ?'),
            content: const Text('Les modifications seront perdues.'),
            actions: [
              TextButton(
                onPressed: () => Navigator.pop(context, true),
                child: const Text('Rester'),
              ),
              FilledButton(
                onPressed: () => Navigator.pop(context, false),
                child: const Text('Quitter'),
              ),
            ],
          ),
        );
        if (stay == false && context.mounted) Navigator.pop(context);
      },
      child: Scaffold(
        appBar: AppBar(
          titleSpacing: 0,
          title: TextField(
            controller: _titleCtrl,
            textInputAction: TextInputAction.next,
            decoration: InputDecoration(
              isCollapsed: true,
              contentPadding: const EdgeInsets.symmetric(vertical: 12),
              border: InputBorder.none,
              hintText: 'Titre de la note',
              hintStyle: TextStyle(
                color: Theme.of(context).colorScheme.onSurfaceVariant,
                fontWeight: FontWeight.w500,
              ),
            ),
            style: Theme.of(context).textTheme.titleLarge?.copyWith(
                  fontWeight: FontWeight.w700,
                ),
            onSubmitted: (_) => _focus.requestFocus(),
          ),
          actions: [
            IconButton(
              icon: Icon(_preview ? Icons.edit_outlined : Icons.visibility_outlined),
              tooltip: _preview ? 'Éditer' : 'Aperçu',
              onPressed: _loading
                  ? null
                  : () => setState(() => _preview = !_preview),
            ),
            IconButton(
              icon: const Icon(Icons.share),
              tooltip: 'Partager',
              onPressed: _boardId == null
                  ? null
                  : () => showShareSheet(
                        context,
                        ref,
                        noteId: widget.noteId,
                        boardId: _boardId!,
                      ),
            ),
            IconButton(
              icon: const Icon(Icons.refresh),
              tooltip: 'Recharger',
              onPressed: _saving ? null : _load,
            ),
            IconButton(
              icon: _saving
                  ? const SizedBox(
                      height: 18,
                      width: 18,
                      child: CircularProgressIndicator(strokeWidth: 2),
                    )
                  : const Icon(Icons.save_outlined),
              tooltip: 'Enregistrer',
              onPressed: _dirty && !_saving ? _save : null,
            ),
          ],
        ),
        body: _loading
            ? const Center(child: CircularProgressIndicator())
            : _error != null
                ? Center(child: Text(_error!))
                : _buildBody(context),
      ),
    );
  }
}

class _MarkdownPreview extends StatelessWidget {
  const _MarkdownPreview({required this.text, required this.onToggleLine});
  final String text;
  final Future<void> Function(int lineIndex) onToggleLine;

  // Tolerant — see `_taskRe` in providers.dart for the rationale.
  static final RegExp _re = RegExp(r'^(\s*)[-*]\s*\[\s*([xX]?)\s*\]\s*(.*)$');

  String _patch(String s) => s.replaceAllMapped(
        RegExp(r'\[\[([^\]]+)\]\]'),
        (m) => '[${m.group(1)}](jot://note/${Uri.encodeComponent(m.group(1)!)})',
      );

  @override
  Widget build(BuildContext context) {
    if (text.trim().isEmpty) {
      return const Center(
        child: Padding(
          padding: EdgeInsets.all(24),
          child: Text('(note vide)'),
        ),
      );
    }

    // Split the note into runs of non-task markdown and individual task lines.
    // Task lines get rendered as a tappable Checkbox row so the user can flip
    // them straight from the preview; everything else flows through Markdown
    // with GitHub Flavored extensions.
    final lines = text.split('\n');
    final widgets = <Widget>[];
    final buf = StringBuffer();
    void flushBuf() {
      if (buf.isEmpty) return;
      widgets.add(_md(context, _patch(buf.toString())));
      buf.clear();
    }

    for (var i = 0; i < lines.length; i++) {
      final m = _re.firstMatch(lines[i]);
      if (m != null) {
        flushBuf();
        final indent = m.group(1)!.length;
        final done = (m.group(2) ?? '').toLowerCase() == 'x';
        final label = (m.group(3) ?? '').trim();
        widgets.add(_TaskRow(
          indent: indent,
          done: done,
          label: label,
          onTap: () => onToggleLine(i),
        ));
      } else {
        buf.writeln(lines[i]);
      }
    }
    flushBuf();
    return ListView(
      padding: const EdgeInsets.fromLTRB(16, 12, 16, 24),
      children: widgets,
    );
  }

  Widget _md(BuildContext context, String data) {
    final theme = Theme.of(context);
    final cs = theme.colorScheme;
    return MarkdownBody(
      data: data,
      selectable: true,
      softLineBreak: true,
      // GFM gives us strikethrough, tables and auto-links. Task lists are
      // intercepted before reaching the markdown widget (see `_TaskRow`).
      extensionSet: md.ExtensionSet.gitHubFlavored,
      onTapLink: (text, href, title) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text('Lien : $text')),
        );
      },
      styleSheet: MarkdownStyleSheet.fromTheme(theme).copyWith(
        p: const TextStyle(fontSize: 16, height: 1.5),
        h1: theme.textTheme.headlineLarge?.copyWith(
          fontWeight: FontWeight.w700,
          color: cs.onSurface,
        ),
        h1Padding: const EdgeInsets.only(top: 16, bottom: 8),
        h2: theme.textTheme.headlineSmall?.copyWith(
          fontWeight: FontWeight.w700,
          color: cs.onSurface,
        ),
        h2Padding: const EdgeInsets.only(top: 14, bottom: 6),
        h3: theme.textTheme.titleLarge?.copyWith(
          fontWeight: FontWeight.w600,
          color: cs.onSurface,
        ),
        h3Padding: const EdgeInsets.only(top: 12, bottom: 4),
        h4: theme.textTheme.titleMedium?.copyWith(fontWeight: FontWeight.w600),
        h5: theme.textTheme.titleSmall?.copyWith(fontWeight: FontWeight.w600),
        h6: theme.textTheme.bodyLarge?.copyWith(fontWeight: FontWeight.w600),
        listBullet: const TextStyle(fontSize: 16, height: 1.5),
        blockquoteDecoration: BoxDecoration(
          color: cs.surfaceContainer,
          border: Border(
            left: BorderSide(color: cs.primary, width: 4),
          ),
        ),
        blockquotePadding: const EdgeInsets.fromLTRB(12, 8, 12, 8),
        code: TextStyle(
          fontFamily: 'monospace',
          backgroundColor: cs.surfaceContainer,
        ),
        codeblockDecoration: BoxDecoration(
          color: cs.surfaceContainer,
          borderRadius: BorderRadius.circular(6),
        ),
        codeblockPadding: const EdgeInsets.all(12),
        horizontalRuleDecoration: BoxDecoration(
          border: Border(top: BorderSide(color: cs.outlineVariant, width: 1)),
        ),
      ),
    );
  }
}

class _TaskRow extends StatelessWidget {
  const _TaskRow({
    required this.indent,
    required this.done,
    required this.label,
    required this.onTap,
  });
  final int indent;
  final bool done;
  final String label;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final cs = Theme.of(context).colorScheme;
    return InkWell(
      onTap: onTap,
      child: Padding(
        padding: EdgeInsets.fromLTRB(8.0 + (indent * 12), 4, 8, 4),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Padding(
              padding: const EdgeInsets.only(top: 2),
              child: Icon(
                done ? Icons.check_box : Icons.check_box_outline_blank,
                color: cs.primary,
                size: 22,
              ),
            ),
            const SizedBox(width: 8),
            Expanded(
              child: MarkdownBody(
                data: label.isEmpty ? ' ' : label,
                softLineBreak: true,
                extensionSet: md.ExtensionSet.gitHubFlavored,
                styleSheet: MarkdownStyleSheet.fromTheme(Theme.of(context)).copyWith(
                  p: TextStyle(
                    fontSize: 16,
                    height: 1.4,
                    decoration: done ? TextDecoration.lineThrough : null,
                    color: done
                        ? cs.onSurface.withValues(alpha: 0.55)
                        : cs.onSurface,
                  ),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// Mobile equivalent of the SPA slash menu — barre persistante d'insertion de
/// blocs. Horizontale en paysage (au-dessus du clavier), verticale en portrait
/// (rail à droite) — économise l'espace selon l'orientation.
class _BlockToolbar extends StatelessWidget {
  const _BlockToolbar({
    required this.axis,
    required this.onInsertPrefix,
    required this.onWrap,
  });
  final Axis axis;
  final void Function(String prefix, {bool newline}) onInsertPrefix;
  final void Function(String left, String right) onWrap;

  @override
  Widget build(BuildContext context) {
    final vertical = axis == Axis.vertical;
    final theme = Theme.of(context);
    return SafeArea(
      top: false,
      left: false,
      right: false,
      child: Container(
        decoration: BoxDecoration(
          color: theme.colorScheme.surfaceContainer,
          border: vertical
              ? Border(left: BorderSide(color: theme.dividerColor))
              : Border(top: BorderSide(color: theme.dividerColor)),
        ),
        width: vertical ? 52 : null,
        height: vertical ? null : 48,
        child: ListView(
          scrollDirection: axis,
          padding: vertical
              ? const EdgeInsets.symmetric(vertical: 6)
              : const EdgeInsets.symmetric(horizontal: 6),
          children: [
            _ToolbarBtn(
              icon: Icons.title,
              tooltip: 'Titre 1',
              onTap: () => onInsertPrefix('# '),
            ),
            _ToolbarBtn(
              icon: Icons.text_fields,
              tooltip: 'Titre 2',
              onTap: () => onInsertPrefix('## '),
            ),
            _ToolbarBtn(
              icon: Icons.format_list_bulleted,
              tooltip: 'Liste',
              onTap: () => onInsertPrefix('- '),
            ),
            _ToolbarBtn(
              icon: Icons.check_box_outline_blank,
              tooltip: 'Tâche',
              onTap: () => onInsertPrefix('- [ ] '),
            ),
            _ToolbarBtn(
              icon: Icons.format_quote,
              tooltip: 'Citation',
              onTap: () => onInsertPrefix('> '),
            ),
            _ToolbarBtn(
              icon: Icons.code,
              tooltip: 'Code',
              onTap: () => onWrap('`', '`'),
            ),
            _ToolbarBtn(
              icon: Icons.format_bold,
              tooltip: 'Gras',
              onTap: () => onWrap('**', '**'),
            ),
            _ToolbarBtn(
              icon: Icons.format_italic,
              tooltip: 'Italique',
              onTap: () => onWrap('_', '_'),
            ),
            _ToolbarBtn(
              icon: Icons.link,
              tooltip: 'Lien interne',
              onTap: () => onWrap('[[', ']]'),
            ),
            _ToolbarBtn(
              icon: Icons.horizontal_rule,
              tooltip: 'Séparateur',
              onTap: () => onInsertPrefix('---\n'),
            ),
          ],
        ),
      ),
    );
  }
}

class _ToolbarBtn extends StatelessWidget {
  const _ToolbarBtn({required this.icon, required this.tooltip, required this.onTap});
  final IconData icon;
  final String tooltip;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return IconButton(
      tooltip: tooltip,
      icon: Icon(icon),
      onPressed: () {
        HapticFeedback.selectionClick();
        onTap();
      },
    );
  }
}

/// Player audio pour les notes `note_type='voice'`. Reçoit les bytes
/// déchiffrés et les nourrit à `audioplayers` via BytesSource.
class _AudioPlayerView extends StatefulWidget {
  const _AudioPlayerView({required this.bytes});
  final Uint8List bytes;
  @override
  State<_AudioPlayerView> createState() => _AudioPlayerViewState();
}

class _AudioPlayerViewState extends State<_AudioPlayerView> {
  late final AudioPlayer _player;
  Duration _position = Duration.zero;
  Duration _duration = Duration.zero;
  bool _playing = false;
  StreamSubscription<Duration>? _posSub;
  StreamSubscription<Duration>? _durSub;
  StreamSubscription<void>? _doneSub;
  StreamSubscription<PlayerState>? _stateSub;

  @override
  void initState() {
    super.initState();
    _player = AudioPlayer();
    _posSub = _player.onPositionChanged.listen((p) {
      if (mounted) setState(() => _position = p);
    });
    _durSub = _player.onDurationChanged.listen((d) {
      if (mounted) setState(() => _duration = d);
    });
    _doneSub = _player.onPlayerComplete.listen((_) {
      if (mounted) setState(() {
        _playing = false;
        _position = Duration.zero;
      });
    });
    _stateSub = _player.onPlayerStateChanged.listen((s) {
      if (mounted) setState(() => _playing = s == PlayerState.playing);
    });
    _player.setSource(BytesSource(widget.bytes));
  }

  @override
  void dispose() {
    _posSub?.cancel();
    _durSub?.cancel();
    _doneSub?.cancel();
    _stateSub?.cancel();
    _player.dispose();
    super.dispose();
  }

  String _fmt(Duration d) {
    final m = d.inMinutes.remainder(60).toString().padLeft(2, '0');
    final s = d.inSeconds.remainder(60).toString().padLeft(2, '0');
    return '$m:$s';
  }

  @override
  Widget build(BuildContext context) {
    final cs = Theme.of(context).colorScheme;
    final maxMs = _duration.inMilliseconds == 0 ? 1.0 : _duration.inMilliseconds.toDouble();
    final pos = _position.inMilliseconds.clamp(0, _duration.inMilliseconds).toDouble();
    return Padding(
      padding: const EdgeInsets.all(24),
      child: Column(
        mainAxisAlignment: MainAxisAlignment.center,
        children: [
          const Spacer(),
          Container(
            width: 140,
            height: 140,
            decoration: BoxDecoration(
              shape: BoxShape.circle,
              color: cs.primaryContainer,
            ),
            child: Icon(Icons.graphic_eq, size: 64, color: cs.onPrimaryContainer),
          ),
          const SizedBox(height: 24),
          Slider(
            value: pos,
            max: maxMs,
            onChanged: (v) => _player.seek(Duration(milliseconds: v.round())),
          ),
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 16),
            child: Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: [
                Text(_fmt(_position), style: const TextStyle(fontFeatures: [FontFeature.tabularFigures()])),
                Text(_fmt(_duration), style: const TextStyle(fontFeatures: [FontFeature.tabularFigures()])),
              ],
            ),
          ),
          const SizedBox(height: 24),
          FloatingActionButton.large(
            heroTag: 'audio-play',
            onPressed: () {
              if (_playing) {
                _player.pause();
              } else {
                _player.resume();
              }
            },
            child: Icon(_playing ? Icons.pause : Icons.play_arrow, size: 40),
          ),
          const Spacer(),
        ],
      ),
    );
  }
}
