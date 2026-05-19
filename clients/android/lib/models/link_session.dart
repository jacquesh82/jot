enum LinkStatus { pending, approved, denied, expired }

LinkStatus linkStatusFromString(String s) {
  switch (s) {
    // Le serveur émet `confirmed` (cf. crates/api/src/routes/link.rs:214).
    case 'approved':
    case 'confirmed':
      return LinkStatus.approved;
    case 'denied':
      return LinkStatus.denied;
    case 'expired':
      return LinkStatus.expired;
    default:
      return LinkStatus.pending;
  }
}

class LinkSession {
  final String token;
  final String? code; // 4-digit pairing code
  final LinkStatus status;
  final String? deviceId;
  final String? jwt;
  final String? expiresAt;

  const LinkSession({
    required this.token,
    required this.status,
    this.code,
    this.deviceId,
    this.jwt,
    this.expiresAt,
  });

  factory LinkSession.fromJson(Map<String, dynamic> j) => LinkSession(
        token: j['token'] as String? ?? '',
        code: j['code'] as String?,
        status: linkStatusFromString(j['status'] as String? ?? 'pending'),
        deviceId: j['device_id'] as String?,
        jwt: j['jwt'] as String?,
        expiresAt: j['expires_at'] as String?,
      );
}
