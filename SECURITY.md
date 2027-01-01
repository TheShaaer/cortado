# Security Policy

## Scope & Design Guarantees

Cortado is designed as a **100% local, user-mode desktop utility**:
- Zero network calls, telemetry, or remote servers.
- Uses only documented, standard user-mode operating system APIs.
- Fail-closed click safety (verifies non-interactive targets before dispatching input; immediately yields on physical cursor movement).

## Reporting a Vulnerability

If you discover a security or safety vulnerability (such as an unsafe UI Automation target bypass, config deserialization issue, or privilege issue):

1. Please **do not** open a public issue with exploit details.
2. Report it privately using GitHub Security Advisories on this repository.
3. Include your OS version, reproduction steps, and expected vs. actual behavior.
