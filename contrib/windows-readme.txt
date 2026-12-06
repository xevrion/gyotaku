gyotaku for Windows (preview)
=============================

Search every screenshot you have taken by the text inside it.

Getting started
---------------

The easiest way is the one-line install in PowerShell, which does all of
this for you and adds gyotaku to the Start menu:

    irm https://gyotaku.app/install.ps1 | iex

By hand:

1. Keep all the files together in one folder you won't delete, for
   example C:\Users\you\AppData\Local\Programs\gyotaku:
     gyotaku-app.exe   the search window
     gyotaku.exe       the background reader and command line
     onnxruntime.dll   Microsoft's ONNX Runtime, used to read text
     msvcp140*.dll, vcruntime140*.dll
                       Microsoft's Visual C++ runtime, which ONNX Runtime
                       needs and a fresh Windows doesn't have
2. Run gyotaku-app.exe. The first time, it asks which folders to read
   (Pictures\Screenshots is where Windows saves Win+PrtScn and the
   Snipping Tool's screenshots) and whether to keep reading new ones in
   the background. Saying yes also starts gyotaku when you sign in.
3. Press Alt+Shift+S anywhere to open or close the search window.
   While it waits it sits in the notification area: click its icon to
   open the window, right-click it for settings or to quit.

The first run downloads the OCR models once (about 22 MB). After that
everything happens on this computer, nothing is uploaded.

Windows may warn that the app is from an unknown publisher, since it isn't
signed yet. Choose "More info" and then "Run anyway".

To remove it: installed with the setup, uninstall it from Settings, Apps.
Otherwise turn off background reading in settings (Ctrl+,), quit from the
notification area icon, and delete the folder. The index lives in %LOCALAPPDATA%\gyotaku and
%APPDATA%\gyotaku.

Problems and ideas: https://github.com/xevrion/gyotaku/issues
