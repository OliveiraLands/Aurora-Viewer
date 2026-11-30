# OliViewer Code Signing Policy

**Last updated:** November 30, 2026

This policy covers official **OliViewer** builds published by **Fernando F. Oliveira (OliveiraLands)** from [`OliveiraLands/Aurora-Viewer`](https://github.com/OliveiraLands/Aurora-Viewer).

> **Independent Fork Notice:** OliViewer is an independent, modified fork based on Aurora Viewer (GPLv3). This code signing policy applies **only** to OliViewer builds and is completely separate from official Aurora Viewer builds and Aurora Viewer's own code signing policy.

---

## 1. Build & Signing Pipeline (Codemagic CI)

Official OliViewer mobile releases are built from public source code in this repository using **Codemagic CI** ([`codemagic.yaml`](../codemagic.yaml)). No signing keys, keystores, passwords, or service account credentials are ever committed to Git; all signing material is stored exclusively in Codemagic's encrypted signing storage and environment groups.

### 1.1. Android (`com.oliveiralands.oliviewer`)

- **Workflow:** `android-release` in [`codemagic.yaml`](../codemagic.yaml).
- **Upload Key Signing:** Codemagic builds the release Rust native library (`arm64-v8a`) and signs the Android App Bundle (`.aab`) and APK using an encrypted upload keystore configured in Codemagic (`android_signing`).
- **Distribution Signing:** Releases published to the **Google Play Store** use **Google Play App Signing**, where Google Play holds and manages the final distribution signing key and re-signs the verified `.aab` for end users.

### 1.2. iOS (`com.oliveiralands.oliviewer`)

- **Workflow:** `ios-release` in [`codemagic.yaml`](../codemagic.yaml).
- **Signing:** Codemagic compiles the Rust static library and Xcode project, signing the `.ipa` using Apple distribution certificates and provisioning profiles managed through **App Store Connect**.

### 1.3. Desktop (Windows, Linux, macOS)

- Official OliViewer desktop builds are not currently signed with an Authenticode or Apple Developer ID code signing certificate.
- If signed Windows (or macOS) desktop releases are added in the future (for example, via a dedicated code signing certificate or SignPath Foundation), this document will be updated with the certificate provider, build pipeline, and release approval rules before the first signed desktop release is published.

---

## 2. Team Roles & Release Approval

- **Maintainer & Release Approver:** Fernando F. Oliveira (**OliveiraLands**)
- Only the project maintainer has access to Codemagic signing credentials, Google Play Console, and App Store Connect, and reviews/triggers every release build.

---

## 3. Privacy & Security

- **Privacy Policy:** [https://oligrid.net/privacy-oliviewer](https://oligrid.net/privacy-oliviewer)
- **Vulnerability Reporting:** See [SECURITY.md](../SECURITY.md) or open a private security advisory on [`OliveiraLands/Aurora-Viewer`](https://github.com/OliveiraLands/Aurora-Viewer).
- **Key Compromise:** If an upload keystore or signing credential is ever suspected of compromise, it will be revoked/rotated immediately (via Google Play App Signing upload key reset and/or Apple Developer certificate revocation) and noted in the release notes.
