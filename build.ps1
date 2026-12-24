$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    New-Item -ItemType Directory -Force -Path bin | Out-Null
    Copy-Item app.cs,ui.xaml bin
    Set-Location bin
Add-Type -AssemblyName System.Drawing
$bmp=New-Object Drawing.Bitmap 64,64
$g=[Drawing.Graphics]::FromImage($bmp)
$g.SmoothingMode="AntiAlias"
$pen=New-Object Drawing.Pen ([Drawing.ColorTranslator]::FromHtml("#5EF2BA")),5
$g.DrawEllipse($pen,10,10,44,44)
foreach($a in 1..4){$g.DrawLine($pen,32,1,32,21);$g.TranslateTransform(64,0);$g.RotateTransform(90)}
$g.FillEllipse($pen.Brush,27,27,10,10)
$f=[IO.File]::Create("$PWD\mira.ico")
$m=New-Object IO.MemoryStream
$bmp.Save($m,[Drawing.Imaging.ImageFormat]::Png)
$writer=New-Object IO.BinaryWriter $f
$writer.Write([byte[]](0,0,1,0,1,0,64,64,0,0,1,0,32,0))
$writer.Write([int]$m.Length)
$writer.Write([int]22)
$writer.Write($m.ToArray())
$writer.Flush()
$f.Close()
$d="C:\Windows\Microsoft.NET\Framework64\v4.0.30319"
& "$d\csc.exe" /nologo /target:winexe /optimize+ /out:Mira.exe /win32icon:mira.ico /resource:mira.ico,icon /resource:ui.xaml,ui /lib:"$d\WPF" /r:WindowsBase.dll,PresentationCore.dll,PresentationFramework.dll,System.Xaml.dll app.cs


    if ($LASTEXITCODE -ne 0) { throw 'Compilation failed' }
    Write-Output "Built $PWD\Mira.exe"
} finally { Pop-Location }
