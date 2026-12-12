# LarOS for Android ARM64 · 0.3.4 alpha 1

This build is for evaluation by the repository owner. Public distribution is pending license review. It has not been tested on a physical Android device. Use a spare device and test data.

## Before installing

Use a phone or tablet running Android 9 or newer with a 64-bit Android system supporting arm64-v8a. A 64-bit processor alone is insufficient. No root, separate terminal, Linux server or Docker installation is needed. Have a browser and Wi-Fi available.

The app checks for at least 2 GiB free before setting up storage. Leave additional room for installed apps and their images. The private virtual disk can grow to 12 GiB. The virtual machine requests 1 to 3 GiB of RAM depending on the device. Older devices may start slowly or run out of memory.

## Install and start

1. Download the ARM64 APK and its checksum. Compare SHA-256 with the release value before opening the file. On a computer, run `sha256sum laros-android-0.3.4-alpha.1-arm64.apk` or use PowerShell `Get-FileHash .\laros-android-0.3.4-alpha.1-arm64.apk`.
2. Open the APK from Downloads. If prompted, allow this particular browser or file manager to install unknown apps. Choose **Install**. Revoke that permission afterward. Keep Play Protect enabled. Stop if Android reports a security warning or a signature mismatch.
3. Open **LarOS**, permit notifications for the ongoing service and tap **Start server**. Keep the device powered. Initial storage preparation and Linux startup can take several minutes.
4. When you see **Server running**, tap **Open panel**. Create the owner account immediately with a unique password. Other apps on the same device can reach the local port.
5. Open **Store**, choose **Memos**, install it and wait until it is running. Open the app, create a test note, stop the server from LarOS and wait for **Server stopped**. Start it again and verify that the note remains.

## Everyday use and updates

The panel and supported web ports are local to this device. A foreground notification provides a stop action. Android can suspend or terminate the service. Start it manually after reboot. Monitor battery and temperature. Image downloads require working internet and DNS. Not every Store image supports ARM64 or works through the local network forwarding.

Back up outside the device before updating. Stop the server first and install a newer APK signed by the same key over the previous version. Do not uninstall to work around a signature error. Removing the app or clearing its storage deletes the entire private server disk. Replacing the APK does not reinstall Linux on an existing disk.

If startup fails, check storage, available memory and 64-bit Android support. For app download failures, verify network access, DNS and available disk space. Do not use this alpha for irreplaceable data.
