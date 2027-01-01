-- Daruma Tauri unsigned release helper.
-- Removes macOS's download quarantine flag from Daruma Tauri only.
-- It does not make the app trustworthy. Only use a copy from the official release.

property appName : "Daruma Tauri.app"
property bundleID : "com.roseaudio.daruma"
property expectedBuild : "__BUILD_STAMP__"

on run
    set installedPath to "/Applications/" & appName
    if pathExists(installedPath) then
        if isDaruma(installedPath) then
            display dialog "Remove the macOS download quarantine from Daruma Tauri in Applications and open it?" & return & return & "This does not check the app for safety." buttons {"Cancel", "Remove and Open"} default button "Remove and Open" with title "Daruma Tauri Quarantine Remover" with icon caution
            if button returned of result is "Remove and Open" then
                try
                    removeQuarantine(installedPath)
                    openDaruma(installedPath)
                on error errMessage
                    display dialog "Could not remove the quarantine flag." & return & return & errMessage buttons {"OK"} default button "OK" with title "Daruma Tauri Quarantine Remover" with icon stop
                end try
            end if
        else
            display dialog "The Daruma Tauri in Applications is from an older build." & return & return & "Drag the new Daruma Tauri from this disk image to Applications, replace the old copy, then open this helper again." buttons {"OK"} default button "OK" with title "Daruma Tauri Quarantine Remover" with icon caution
        end if
    else
        display dialog "Daruma Tauri is not in Applications yet." & return & return & "Drag the new Daruma Tauri from this disk image to Applications, then open this helper again and choose Remove and Open." buttons {"OK"} default button "OK" with title "Daruma Tauri Quarantine Remover" with icon note
    end if
    quit
end run

on open droppedItems
    set removedCount to 0
    repeat with droppedItem in droppedItems
        set targetPath to POSIX path of droppedItem
        if targetPath ends with "/" then set targetPath to text 1 thru -2 of targetPath
        if targetPath starts with "/Volumes/" then
            display dialog "That copy is still on the disk image." & return & return & "Drag it to Applications first, then try again." buttons {"OK"} default button "OK" with title "Daruma Tauri Quarantine Remover" with icon note
        else if isDaruma(targetPath) then
            try
                removeQuarantine(targetPath)
                set removedCount to removedCount + 1
            on error errMessage
                display dialog "Could not remove the quarantine flag." & return & return & errMessage buttons {"OK"} default button "OK" with title "Daruma Tauri Quarantine Remover" with icon stop
            end try
        else
            display dialog "That app is not the Daruma Tauri from this release." & return & return & "Drag the new Daruma Tauri from this disk image." buttons {"OK"} default button "OK" with title "Daruma Tauri Quarantine Remover" with icon caution
        end if
    end repeat
    if removedCount > 0 then
        display dialog "Quarantine removed from Daruma Tauri." & return & return & "You can open Daruma Tauri now." buttons {"OK"} default button "OK" with title "Daruma Tauri Quarantine Remover" with icon note
    end if
    quit
end open

on pathExists(targetPath)
    try
        do shell script "test -d " & quoted form of targetPath
        return true
    on error
        return false
    end try
end pathExists

on isDaruma(targetPath)
    try
        set plistPath to targetPath & "/Contents/Info.plist"
        set foundID to do shell script "/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' " & quoted form of plistPath
        set foundBuild to do shell script "/usr/libexec/PlistBuddy -c 'Print :DarumaUnsignedBuild' " & quoted form of plistPath
        return foundID is bundleID and foundBuild is expectedBuild
    on error
        return false
    end try
end isDaruma

on removeQuarantine(targetPath)
    try
        do shell script "xattr -dr com.apple.quarantine " & quoted form of targetPath
    on error errMessage
        if errMessage contains "No such xattr" then return
        error errMessage
    end try
end removeQuarantine

on openDaruma(targetPath)
    do shell script "open " & quoted form of targetPath
end openDaruma
