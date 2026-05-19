import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:jot_mobile/services/crypto.dart';

void main() {
  final crypto = JotCrypto.instance;

  group('AES-256-GCM (matches Rust wire format: nonce||cipher||mac)', () {
    test('round-trips arbitrary plaintext', () async {
      final key = Uint8List.fromList(List<int>.generate(32, (i) => i));
      final pt = Uint8List.fromList(
        'sketches on the train — éàü 🚂'.codeUnits,
      );
      final blob = await crypto.encrypt(key, pt);
      // 12-byte nonce + ciphertext (== pt.length) + 16-byte tag.
      expect(blob.length, pt.length + 12 + 16);
      final recovered = await crypto.decrypt(key, blob);
      expect(recovered, equals(pt));
    });

    test('decrypt rejects a tampered tag', () async {
      final key = Uint8List(32);
      final blob = await crypto.encrypt(key, Uint8List.fromList([1, 2, 3]));
      blob[blob.length - 1] ^= 0x01;
      expect(() => crypto.decrypt(key, blob), throwsA(isA<Object>()));
    });

    test('decrypt rejects a blob shorter than nonce+tag', () async {
      final key = Uint8List(32);
      expect(
        () => crypto.decrypt(key, Uint8List(10)),
        throwsA(isA<FormatException>()),
      );
    });

    test('two encrypts of the same plaintext produce different blobs', () async {
      final key = Uint8List.fromList(List<int>.generate(32, (i) => 7));
      final pt = Uint8List.fromList([42]);
      final a = await crypto.encrypt(key, pt);
      final b = await crypto.encrypt(key, pt);
      expect(a, isNot(equals(b))); // random nonce
    });
  });

  group('HKDF derivation', () {
    test('deriveDekFromBek is deterministic and 32 bytes', () async {
      final bek = Uint8List.fromList(List<int>.generate(32, (i) => i));
      final id = '11111111-1111-1111-1111-111111111111';
      final a = await crypto.deriveDekFromBek(bek, id);
      final b = await crypto.deriveDekFromBek(bek, id);
      expect(a.length, 32);
      expect(a, equals(b));
    });

    test('deriveDekFromBek diverges across note ids', () async {
      final bek = Uint8List(32);
      final a = await crypto.deriveDekFromBek(
        bek,
        '11111111-1111-1111-1111-111111111111',
      );
      final b = await crypto.deriveDekFromBek(
        bek,
        '22222222-2222-2222-2222-222222222222',
      );
      expect(a, isNot(equals(b)));
    });

    test('deriveWrapKey is deterministic for a given shared secret', () async {
      final shared = Uint8List.fromList(List<int>.generate(32, (i) => 7));
      final a = await crypto.deriveWrapKey(shared);
      final b = await crypto.deriveWrapKey(shared);
      expect(a, equals(b));
      expect(a, isNot(equals(shared)));
    });

    test('uuid parsing rejects malformed input', () async {
      final bek = Uint8List(32);
      expect(
        () => crypto.deriveDekFromBek(bek, 'not-a-uuid'),
        throwsA(isA<FormatException>()),
      );
    });
  });

  group('X25519', () {
    test('keypair generation produces 32-byte priv and pub keys', () async {
      final kp = await crypto.generateIdentityKeyPair();
      expect(kp.privKey.length, 32);
      expect(kp.pubKey.length, 32);
    });

    test('publicKeyFromPrivate matches generateIdentityKeyPair', () async {
      final kp = await crypto.generateIdentityKeyPair();
      final pub = await crypto.publicKeyFromPrivate(kp.privKey);
      expect(pub, equals(kp.pubKey));
    });

    test('shared secret is symmetric (Alice/Bob agree)', () async {
      final a = await crypto.generateIdentityKeyPair();
      final b = await crypto.generateIdentityKeyPair();
      final ab = await crypto.sharedSecret(myPriv: a.privKey, peerPub: b.pubKey);
      final ba = await crypto.sharedSecret(myPriv: b.privKey, peerPub: a.pubKey);
      expect(ab, equals(ba));
      expect(ab.length, 32);
    });
  });

  group('hex helpers', () {
    test('hex/hexDecode round-trip', () {
      final bytes = Uint8List.fromList([0, 1, 15, 16, 254, 255]);
      final encoded = JotCrypto.hex(bytes);
      expect(encoded, '00010f10feff');
      expect(JotCrypto.hexDecode(encoded), equals(bytes));
    });

    test('hexDecode rejects odd-length input', () {
      expect(
        () => JotCrypto.hexDecode('abc'),
        throwsA(isA<FormatException>()),
      );
    });
  });
}
