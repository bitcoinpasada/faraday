# Starting a Gigabyte computer from the stick

**Kind:** Reference
**Status:** Draft: the keys and menu names below are not yet checked against the maker's own documentation or the app

## Before you start

On Linux, have the disk's passphrase or recovery key ready if it is unlocked by the TPM.

This page is for Gigabyte and AORUS desktop boards and laptops.

## Steps

1. Plug the stick in.

2. Restart the computer.

3. When the Gigabyte or AORUS logo appears, press Delete on a desktop board, F2 on a laptop.

If it doesn't open, use Faraday Starter's Restart into the BIOS.

4. Look for the tab named Boot (on newer desktop boards, Settings or BIOS), then the entry Secure Boot, and set Secure Boot Enable to Disabled; on a laptop, Security → Secure Boot → Disabled. Press F10 to save and restart.

If the Secure Boot setting cannot be found: exit the BIOS without saving changes. Windows starts as before.

## Choosing the stick

5. The computer restarts. Press F12 when the Gigabyte or AORUS logo appears. On Windows, do it on this restart, before Windows starts.

6. In the list of boot devices, choose the stick. If it is listed twice, choose the one that starts with UEFI.

The stick is listed under the name printed on it (SanDisk, Kingston…), often after "UEFI:", not as Windows Boot Manager, a Linux name such as ubuntu, or the computer's own disk.

## Afterwards

7. Turn the computer off from Faraday and pull the stick out.

8. Turn Secure Boot back on: press Delete on a desktop board, F2 on a laptop when the Gigabyte or AORUS logo appears, set the same entry → Enabled, and press F10. Do it before Windows starts.

## If something is different

The BitLocker recovery key: Windows asks for it if it starts with Secure Boot off, and on some computers even after Secure Boot is back on. Before the restart, Faraday Starter's Temporarily suspend BitLocker suspends it for the next 3 starts. If Windows asks while Secure Boot is off, turn the computer off and turn Secure Boot back on; Windows then starts without the key.

Menu names differ between models and BIOS versions.

## Sources

To be checked against the maker's own support pages before this page is marked checked.
