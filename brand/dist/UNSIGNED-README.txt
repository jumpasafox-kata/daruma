DARUMA — UNSIGNED macOS BUILD

This copy is not notarized by Apple. macOS will warn the first time it opens.
Use the Daruma from this disk image. The helper rejects older installed copies.

FIRST RUN
1. Drag Daruma to Applications and replace any old copy.
2. Right-click "Remove Quarantine.app" and choose Open.
   If you do not see Open, open System Settings > Privacy & Security and choose
   Open Anyway for "Remove Quarantine".
3. The helper offers to remove the download flag from Daruma in Applications
   and open it. Choose Remove and Open.
   If you installed Daruma somewhere else, drag that Daruma.app onto the helper.

The helper removes macOS's com.apple.quarantine flag from Daruma only. It does
not check the app for safety. It only accepts the build stamped in this image.
Download only from the official Daruma release page, and compare the SHA-256
published beside the DMG before you open the helper.

MANUAL COMMAND
If you prefer Terminal:
  xattr -dr com.apple.quarantine /Applications/Daruma.app
  open /Applications/Daruma.app

This removes the download warning. It is not a substitute for code signing or
notarization.
