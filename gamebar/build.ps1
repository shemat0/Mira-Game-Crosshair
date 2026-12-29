$ErrorActionPreference='Stop'
$root=(Resolve-Path "$PSScriptRoot\..").Path
$work="$root\target\gamebar"
$pkg="$work\package"
$sdk="$work\sdk"
$kits="${env:ProgramFiles(x86)}\Windows Kits\10"
$version='10.0.26100.0'
$bin="$kits\bin\$version\x64"
$vs=& "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (!$vs) {throw 'Install Visual Studio with MSVC x64 and the Windows SDK.'}
New-Item -ItemType Directory -Force "$pkg\GameBar" | Out-Null
if (!(Test-Path "$work\sdk.zip")) {
 Invoke-WebRequest 'https://api.nuget.org/v3-flatcontainer/microsoft.gaming.xboxgamebar/7.3.2607010/microsoft.gaming.xboxgamebar.7.3.2607010.nupkg' -OutFile "$work\sdk.zip"
}
if((Get-FileHash "$work\sdk.zip").Hash -ne '20230E0A1544EBB391764E13CDBAA1EDA86239968444B599FCC9FA1E3D748FF1'){throw 'Invalid Game Bar SDK archive'}
Expand-Archive "$work\sdk.zip" -DestinationPath $sdk -Force
Push-Location $work
try{
 & "$bin\cppwinrt.exe" -in "$sdk\lib\uap10.0" -ref "$kits\UnionMetadata\$version\Windows.winmd" -out projection
 if($LASTEXITCODE){throw 'WinRT projection failed'}
 $cmd='call "'+$vs+'\VC\Auxiliary\Build\vcvars64.bat" >nul && cl /nologo /std:c++20 /utf-8 /EHsc /O1 /Zc:__cplusplus /MD /bigobj /DWINAPI_FAMILY=WINAPI_FAMILY_APP /Iprojection /I"'+$kits+'\Include\'+$version+'\cppwinrt" "'+$PSScriptRoot+'\widget.cpp" /Fe:package\MiraWidget.exe /link /APPCONTAINER /SUBSYSTEM:WINDOWS /LIBPATH:"%VCToolsInstallDir%lib\x64\store" windowsapp.lib'
 $cmd=$cmd.Replace('%VCToolsInstallDir%','!VCToolsInstallDir!')
 & cmd.exe /V:ON /d /c $cmd
 if($LASTEXITCODE){throw 'Widget build failed'}
 Copy-Item "$sdk\runtimes\win10-x64\native\*","$sdk\lib\uap10.0\*.winmd","$sdk\private\*.winmd","$sdk\license.txt" -Destination $pkg -Force
 $text=Get-Content "$sdk\readme.txt" -Raw
 $proxy=[regex]::Match($text,'(?s)<Extension Category="windows.activatableClass.proxyStub">.*?</Extension>').Value
 if(!$proxy){throw 'SDK metadata missing'}
 # The SDK readme repeats a GUID. Use the interface IDs from the shipped metadata.
 & "$bin\cppwinrt.exe" -in "$sdk\private" -ref "$kits\UnionMetadata\$version\Windows.winmd" "$sdk\lib\uap10.0" -out priv
 if($LASTEXITCODE){throw 'SDK metadata projection failed'}
 $guids=@{}
 foreach($line in Get-Content 'priv\winrt\impl\Microsoft.Gaming.XboxGameBar.Private.0.h'){
   if($line -match 'guid_v<.+Private::(\w+)>.+// ([0-9A-Fa-f-]{36})'){$guids[$Matches[1]]=$Matches[2]}
 }
 $proxy=[regex]::Replace($proxy,'<Interface Name="[^"]+\.([a-zA-Z0-9_]+)" InterfaceId="([^"]+)"',[System.Text.RegularExpressions.MatchEvaluator]{
 param($m)
 $id=$guids[$m.Groups[1].Value]
 if(!$id){return $m.Value}
 $m.Value.Replace($m.Groups[2].Value,$id)
 })
 $names='XboxGameBarWidget','XboxGameBarWidgetActivatedEventArgs','XboxGameBarWidgetControl','XboxGameBarWidgetActivity','XboxGameBarWidgetNotificationBuilder','XboxGameBarWidgetNotificationManager','XboxGameBarWidgetRecordingManager','XboxGameBarAppTargetTracker','XboxGameBarForegroundWorker'
 $classes=($names|ForEach-Object {'<ActivatableClass ActivatableClassId="Microsoft.Gaming.XboxGameBar.'+$_+'" ThreadingModel="both"/>'}) -join [Environment]::NewLine
 $manifest=(Get-Content "$PSScriptRoot\AppxManifest.xml" -Raw).Replace('<!-- SDK proxies -->',$proxy).Replace('<!-- SDK classes -->',$classes)
 [IO.File]::WriteAllText("$pkg\AppxManifest.xml",$manifest)
 Add-Type -AssemblyName System.Drawing
 $sourceIcon=[Drawing.Icon]::new("$root\mira.ico",128,128)
 $icon=[Drawing.Icon]::FromHandle($sourceIcon.Handle)
 foreach($asset in @('Icon,44,44','Tile,150,150','Splash,620,300','Store,50,50','icon.scale-100,44,44')){
  $name,$w,$h=$asset.Split(',')
  $b=[Drawing.Bitmap]::new([int]$w,[int]$h)
  $g=[Drawing.Graphics]::FromImage($b)
  $n=[Math]::Min([int]$h,128)
  $g.DrawIcon($icon,[Drawing.Rectangle]::new(([int]$w-$n)/2,([int]$h-$n)/2,$n,$n))
  $b.Save("$pkg\GameBar\$name.png",[Drawing.Imaging.ImageFormat]::Png)
  $g.Dispose();$b.Dispose()
 }
 $icon.Dispose()
 $sourceIcon.Dispose()
 & "$bin\makeappx.exe" pack /o /d package /p MiraWidget.msix | Select-Object -Last 6
 if($LASTEXITCODE){throw 'Package validation failed'}
 Compress-Archive -Path "$pkg\*" -DestinationPath "$PSScriptRoot\widget.zip" -Force
}finally{Pop-Location}
