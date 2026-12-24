---
rubrique: Parcours
titre: "Sign an application"
resume: "A signature links a file to a release key and makes changes to the signed file detectable."
mots: ["updates", "public key", "private key", "notarisation", "security", "Gatekeeper"]
---

The private key signs each update file. HelloPhotons includes the public key, which can verify the signature without granting the ability to sign. If the download differs from the signed file, installation is refused. HelloPhotons also checks that the advertised version matches the version recorded in the signature. [Tauri documentation](https://v2.tauri.app/plugin/updater/)

On macOS, Developer ID links the application to its publisher. Notarisation adds an automated check by Apple. Gatekeeper can consult the resulting ticket when it checks the application on first launch. [Apple documentation](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution)

## Exercise

The update catalogue announces version 0.1.2 but offers a genuine file signed for 0.1.1. Should HelloPhotons install it?

<details>
<summary>Check your answer</summary>
No. The signature is valid for this file, but the signed version differs from the advertised version. Installation is refused.
</details>
