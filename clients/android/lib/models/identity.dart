class Identity {
  final String id;
  final String? name;
  final String? lang;
  final String? publicKeyX25519;

  const Identity({required this.id, this.name, this.lang, this.publicKeyX25519});

  factory Identity.fromJson(Map<String, dynamic> j) => Identity(
        id: j['id'] as String,
        name: (j['friendly_name'] ?? j['name']) as String?,
        lang: j['lang'] as String?,
        publicKeyX25519: j['public_key_x25519'] as String?,
      );
}

class ShareEntry {
  final String sharedWithId;
  final String? sharedWithName;
  final String createdAt;
  final String permission;
  final String? publicKeyX25519;

  const ShareEntry({
    required this.sharedWithId,
    required this.sharedWithName,
    required this.createdAt,
    required this.permission,
    required this.publicKeyX25519,
  });

  factory ShareEntry.fromJson(Map<String, dynamic> j) => ShareEntry(
        sharedWithId: j['shared_with_id'] as String,
        sharedWithName: j['shared_with_name'] as String?,
        createdAt: j['created_at'] as String,
        permission: j['permission'] as String? ?? 'read',
        publicKeyX25519: j['public_key_x25519'] as String?,
      );
}

class Contact {
  final String identityId;
  final String name;
  final String? publicKeyX25519;

  const Contact({required this.identityId, required this.name, this.publicKeyX25519});

  factory Contact.fromJson(Map<String, dynamic> j) => Contact(
        identityId: (j['id'] ?? j['identity_id']) as String,
        name: (j['friendly_name'] ?? j['name'] ?? j['id']) as String,
        publicKeyX25519: j['public_key_x25519'] as String?,
      );
}
