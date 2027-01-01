DARUMA TAURI — UNSIGNED macOS BUILD

This copy is not notarized by Apple. macOS will warn the first time it opens.
Use the Daruma Tauri from this disk image. The helper rejects older installed copies.

FIRST RUN
1. Drag Daruma Tauri to Applications and replace any old copy.
2. Right-click "Remove Quarantine.app" and choose Open.
   If you do not see Open, open System Settings > Privacy & Security and choose
   Open Anyway for "Remove Quarantine".
3. The helper offers to remove the download flag from Daruma Tauri in Applications
   and open it. Choose Remove and Open.
   If you installed Daruma Tauri somewhere else, drag that Daruma Tauri.app onto the helper.

The helper removes macOS's com.apple.quarantine flag from Daruma Tauri only. It does
not check the app for safety. It only accepts the build stamped in this image.
Download only from the official Daruma Tauri release page, and compare the SHA-256
published beside the DMG before you open the helper.

MANUAL COMMAND
If you prefer Terminal:
  xattr -dr com.apple.quarantine "/Applications/Daruma Tauri.app"
  open "/Applications/Daruma Tauri.app"

This removes the download warning. It is not a substitute for code signing or
notarization.
