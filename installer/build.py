"""Build a per-user Windows Installer package with the system MSI engine."""
import ctypes as C
from pathlib import Path
import subprocess
import uuid
import os

root=Path(__file__).resolve().parents[1]
src=root/"Crosshair Mira.exe"
work=root/"target"/"msi"
work.mkdir(parents=True,exist_ok=True)
os.chdir(work)
msi=C.WinDLL("msi")
H=C.c_uint
def call(name,*args):
    code=getattr(msi,"Msi"+name)(*args)
    if code:
        raise OSError(code,name)

package=work/"CrosshairMira-Setup.msi"
db=H()
call("OpenDatabaseW",str(package),C.c_void_p(3),C.byref(db))
summary=H()
call("GetSummaryInformationW",db,None,15,C.byref(summary))
for key,value in {2:"Installation Database",3:"Crosshair Mira",4:"Crosshair Mira",7:"x64;1033",9:"{"+str(uuid.uuid4()).upper()+"}",14:500,15:10,18:"Mira MSI builder"}.items():
    num=isinstance(value,int)
    call("SummaryInfoSetPropertyW",summary,key,3 if num else 30,value if num else 0,None,None if num else value)
call("SummaryInfoPersist",summary)
call("CloseHandle",summary)

def table(name,columns,types,rows,keys=1):
    fields=columns.split()
    data=[fields,types.split(),[name,*fields[:keys]]]
    for row in rows:
        assert len(row)==len(fields),(name,row)
        data.append(row)
    file=name+".idt"
    Path(file).write_bytes("".join("\t".join(map(str,row))+"\r\n" for row in data).encode("ascii"))
    print(name,flush=True)
    call("DatabaseImportW",db,str(work),file)

def stream(name,file):
    view=H()
    call("DatabaseOpenViewW",db,"INSERT INTO "+chr(96)+"_Streams"+chr(96)+" (Name, Data) VALUES (?, ?)",C.byref(view))
    record=msi.MsiCreateRecord(2)
    call("RecordSetStringW",record,1,name)
    call("RecordSetStreamW",record,2,str(file))
    call("ViewExecute",view,record)
    call("CloseHandle",record)
    call("CloseHandle",view)

table("Property","Property Value","s72 l0",{
 "ProductName":"Crosshair Mira","ProductVersion":"0.3.16","ProductLanguage":1033,
 "ProductCode":"{4D4D0BFF-A8BE-4A46-A4DD-FA2091A16386}",
 "UpgradeCode":"{26C7B32F-ADFD-4E88-9287-10B33081A485}","Manufacturer":"Crosshair Mira",
 "ARPNOMODIFY":1,"ARPPRODUCTICON":"Mira.ico",
 "DefaultUIFont":"Main","SecureCustomProperties":"STARTMENU;DESKTOP;OLDER;INSTALLDIR",
 "ARPURLINFOABOUT":"https://github.com/shemat0/Mira-Game-Crosshair"}.items())
table("Directory","Directory Directory_Parent DefaultDir","s72 S72 l255",[
 ("TARGETDIR","","SourceDir"),("LocalAppDataFolder","TARGETDIR","."),("Programs","LocalAppDataFolder","Programs"),
 ("INSTALLDIR","Programs","Mira|Crosshair Mira"),("DesktopFolder","TARGETDIR","."),("ProgramMenuFolder","TARGETDIR",".")])
table("Feature","Feature Feature_Parent Title Description Display Level Directory_ Attributes","s38 S38 L64 L255 I2 i2 S72 i2",[("Main","","Crosshair Mira","",1,1,"INSTALLDIR",0)])
table("Component","Component ComponentId Directory_ Attributes Condition KeyPath","s72 S38 s72 i2 S255 S72",[
 ("App","{CF14BC4C-F4F6-4E2C-9968-D29C3D0C8568}","INSTALLDIR",256,"","Mira"),
 ("Desk","{7BC0A052-1A03-4505-828B-F589591A76D4}","DesktopFolder",260,"DESKTOP=1","DeskReg"),
 ("Menu","{0A6E3719-6B53-4554-9CBF-997D9529A8AC}","ProgramMenuFolder",260,"STARTMENU=1","MenuReg")])
table("Registry","Registry Root Key Name Value Component_","s72 i2 l255 L255 L0 s72",[(c+"Reg",1,r"Software\CrosshairMira\Installer",c,"1",c) for c in ["Menu","Desk"]]+[
 ("Location",1,r"Software\CrosshairMira\Installer","Location","[INSTALLDIR]","App")])
table("Signature","Signature FileName MinVersion MaxVersion MinSize MaxSize MinDate MaxDate Languages","s72 s255 S20 S20 I4 I4 I4 I4 S255",[])
table("RegLocator","Signature_ Root Key Name Type","s72 i2 s255 S255 I2",[
 ("PreviousPath",1,r"Software\CrosshairMira\Installer","Location",18)])
table("AppSearch","Property Signature_","s72 s72",[("PREVIOUSPATH","PreviousPath")],2)
table("CustomAction","Action Type Source Target","s72 i2 S72 S255",[("RestorePath",51,"INSTALLDIR","[PREVIOUSPATH]")])
table("FeatureComponents","Feature_ Component_","s38 s72",[("Main",c) for c in ["App","Menu","Desk"]],2)
table("File","File Component_ FileName FileSize Version Language Attributes Sequence","s72 s72 l255 i4 S72 S20 I2 i2",[("Mira","App","Mira.exe|Crosshair Mira.exe",src.stat().st_size,"0.3.0.16","",512,1)])
table("Media","DiskId LastSequence DiskPrompt Cabinet VolumeLabel Source","i2 i4 L64 S255 S32 S72",[(1,1,"","#Mira.cab","","")])
table("Shortcut","Shortcut Directory_ Name Component_ Target Arguments Description Hotkey Icon_ IconIndex ShowCmd WkDir","s72 s72 l128 s72 s72 S255 L255 I2 S72 I2 I2 S72",[
 (c,d,"Mira|Crosshair Mira",c,"[#Mira]","","Crosshair Mira","","Mira.ico",0,1,"INSTALLDIR") for c,d in [("Menu","ProgramMenuFolder"),("Desk","DesktopFolder")]])
Path("Icon").mkdir(exist_ok=True)
Path("Icon/Mira.ico").write_bytes((root/"mira.ico").read_bytes())
table("Icon","Name Data","s72 v0",[("Mira.ico","Mira.ico")])
table("Upgrade","UpgradeCode VersionMin VersionMax Language Attributes Remove ActionProperty","s38 S20 S20 S255 i4 S255 s72",[("{26C7B32F-ADFD-4E88-9287-10B33081A485}","","0.3.16","",1,"","OLDER")],5)
table("TextStyle","TextStyle FaceName Size Color StyleBits","s72 s32 i2 I4 I2",[("Main","Segoe UI",10,"",0),("Title","Segoe UI",16,"",1)])
table("Dialog","Dialog HCentering VCentering Width Height Attributes Title Control_First Control_Default Control_Cancel","s72 i2 i2 i2 i2 i4 L128 s50 S50 S50",[
 ("Setup",50,50,365,227,3,"Crosshair Mira Setup","Path","Install","Cancel"),
 ("Browse",50,50,330,247,3,"Choose installation folder","Folders","OK","Cancel")])
table("Control","Dialog_ Control Type X Y Width Height Attributes Property Text Control_Next Help","s72 s50 s20 i2 i2 i2 i2 i4 S50 L0 S50 L50",[
 ("Setup","Title","Text",18,12,329,25,3,"","{&Title}Crosshair Mira   /   Beta 16","",""),
 ("Setup","Caption","Text",19,48,325,15,3,"","Installation folder for this Windows account","",""),
 ("Setup","Path","PathEdit",19,65,247,19,3,"INSTALLDIR","","Browse",""),
 ("Setup","Browse","PushButton",272,63,74,22,3,"","Browse...","Desktop",""),
 ("Setup","Shortcuts","Text",19,101,325,15,3,"","Optional shortcuts","",""),
 ("Setup","Desktop","CheckBox",19,119,320,17,3,"DESKTOP","Create a desktop shortcut","Menu",""),
 ("Setup","Menu","CheckBox",19,140,320,17,3,"STARTMENU","Add a shortcut to the Start menu","Install",""),
 ("Setup","Install","PushButton",184,184,77,24,3,"","Install","Cancel",""),
 ("Setup","Cancel","PushButton",269,184,77,24,3,"","Cancel","Path",""),
 ("Browse","Folders","DirectoryCombo",12,12,235,70,3,"INSTALLDIR","","Up",""),
 ("Browse","Up","PushButton",252,10,30,20,3,"","Up","New",""),
 ("Browse","New","PushButton",286,10,32,20,3,"","New","List",""),
 ("Browse","List","DirectoryList",12,38,306,130,3,"INSTALLDIR","","Path",""),
 ("Browse","Path","PathEdit",12,175,306,19,3,"INSTALLDIR","","OK",""),
 ("Browse","OK","PushButton",156,210,77,23,3,"","OK","Cancel",""),
 ("Browse","Cancel","PushButton",241,210,77,23,3,"","Cancel","Folders","")],2)
table("CheckBox","Property Value","s72 S64",[("STARTMENU","1"),("DESKTOP","1")])
table("ControlEvent","Dialog_ Control_ Event Argument Condition Ordering","s72 s50 s50 s255 S255 I2",[
 ("Setup","Browse","[BeforeBrowse]","[INSTALLDIR]","1",1),
 ("Setup","Browse","SpawnDialog","Browse","1",2),
 ("Browse","Up","DirectoryListUp","0","1",1),
 ("Browse","New","DirectoryListNew","0","1",1),
 ("Browse","OK","SetTargetPath","INSTALLDIR","1",1),
 ("Browse","OK","EndDialog","Return","1",2),
 ("Browse","Cancel","[INSTALLDIR]","[BeforeBrowse]","1",1),
 ("Browse","Cancel","EndDialog","Return","1",2),
 ("Setup","Install","SetTargetPath","INSTALLDIR","1",1),
 ("Setup","Install","EndDialog","Return","1",2),
 ("Setup","Cancel","EndDialog","Exit","1",1)],5)
base=[("FindRelatedProducts","",25),("AppSearch","",50),("RestorePath","PREVIOUSPATH AND NOT INSTALLDIR",100),("CostInitialize","",800),("FileCost","",900),("CostFinalize","",1000)]
for kind,actions in [("UI",[("Setup","NOT Installed AND NOT REMOVE",1100),("ExecuteAction","",1300)]),
 ("Execute",[(n,"",i) for i,n in [(1400,"InstallValidate"),(1450,"RemoveExistingProducts"),(1500,"InstallInitialize"),(1600,"ProcessComponents"),(1800,"UnpublishFeatures"),(2600,"RemoveRegistryValues"),(3200,"RemoveShortcuts"),(3500,"RemoveFiles"),(4000,"InstallFiles"),(4500,"CreateShortcuts"),(5000,"WriteRegistryValues"),(6000,"RegisterUser"),(6100,"RegisterProduct"),(6200,"PublishFeatures"),(6300,"PublishProduct"),(6600,"InstallFinalize")]])]:
    table("Install"+kind+"Sequence","Action Condition Sequence","s72 S255 I2",base+actions)
Path("Mira").write_bytes(src.read_bytes())
subprocess.run(["makecab.exe","Mira","Mira.cab"],check=True,stdout=subprocess.DEVNULL)
stream("Mira.cab",work/"Mira.cab")
call("DatabaseCommit",db)
call("CloseHandle",db)
(root/package.name).write_bytes(package.read_bytes())
