' Lance SafeLoad sans fenetre de console. Double-clic = démon caché.
Set sh = CreateObject("WScript.Shell")
dir = "E:\Outils\SafeLoad2"
sh.CurrentDirectory = dir
sh.Run """" & dir & "\safeload.exe"" serve", 0, False
