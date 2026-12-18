' SafeLoad — lanceur sans fenêtre
' Double-clic = démon caché en arrière-plan.
' WindowStyle 0 = caché, True = ne pas attendre.
Set sh = CreateObject("WScript.Shell")
sh.CurrentDirectory = "E:\Outils\SafeLoad2"
sh.Run "safeload.exe serve", 0, False
