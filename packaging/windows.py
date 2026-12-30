"""Run from repo root on Windows with 64-bit CPython 3.10-3.12 after cargo build --release."""
from pathlib import Path
import os, msilib as m, msilib.schema as schema, msilib.sequence as sequence, uuid, hashlib, re
assert m.AMD64
version=re.search(r'version\s*=\s*"([0-9.]+)"',Path("Cargo.toml").read_text()).group(1)
out=Path("dist")
out.mkdir(exist_ok=True)
package=out/f"AlphaScope-{version}-x64.msi"
upgrade="{B1771226-F541-489E-AC25-663929FA329F}"
def guid(key):
    return "{"+str(uuid.uuid5(uuid.UUID(upgrade),key)).upper()+"}"
db=m.init_database(str(package),schema,"AlphaScope",guid("product-"+version),version,"Alpha Workroom")
def add(name,*rows):
    m.add_data(db,name,list(rows))
summary=db.GetSummaryInformation(20)
summary.SetProperty(m.PID_WORDCOUNT,10)
summary.SetProperty(m.PID_PAGECOUNT,500)
summary.Persist()
add("Property",("UpgradeCode",upgrade),("ARPPRODUCTICON","scope.ico"),("ARPURLINFOABOUT","https://github.com/AlphaWorkroom/AlphaScope"),("ARPNOMODIFY","1"),("SecureCustomProperties","OLDER;NEWER"))
add("Upgrade",(upgrade,None,version,None,0,None,"OLDER"),(upgrade,version,None,None,2,None,"NEWER"))
add("LaunchCondition",("NOT NEWER","A newer version of AlphaScope is installed."))
add("Icon",("scope.ico",m.Binary("assets/alphascope.ico")))
add("Directory",("TARGETDIR",None,"SourceDir"),("LocalAppDataFolder","TARGETDIR","."),("Programs","LocalAppDataFolder","Programs"),("APPDIR","Programs","ASCOPE|AlphaScope"),("ProgramMenuFolder","TARGETDIR","."))
add("Feature",("Main",None,"AlphaScope","USB microscope viewer",1,1,"APPDIR",0))
cab=m.CAB("AlphaScope.cab")
files=[("Viewer","target/release/alphascope.exe","ASCOPE.EXE|AlphaScope.exe"),("Licence","LICENSE","LICENSE"),("Fonts","assets/FONT-LICENSE.txt","FONTS.TXT|Font-Licence.txt"),("Notices","packaging/ThirdParty.txt","NOTICES.TXT|ThirdParty.txt")]
for key,path,name in files:
    add("Component",(key,guid(key),"APPDIR",260 if key=="Viewer" else 256,None,"InstallKey" if key=="Viewer" else key))
    add("FeatureComponents",("Main",key))
    seq,_=cab.append(path,name,key)
    add("File",(key,key,name,os.path.getsize(path),version+".0" if key=="Viewer" else None,None,512,seq))
add("Registry",("InstallKey",1,r"Software\Alpha Workroom\AlphaScope","InstallLocation","[APPDIR]","Viewer"))
add("Shortcut",("StartMenu","ProgramMenuFolder","ASCOPE|AlphaScope","Viewer","[#Viewer]",None,"AlphaScope by Alpha Workroom",None,"scope.ico",0,1,"APPDIR"))
for table in ["InstallExecuteSequence","InstallUISequence","AdminExecuteSequence","AdminUISequence","AdvtExecuteSequence"]:
    for action,cond,seq in getattr(sequence,table,[]):
        if action=="LaunchConditions":seq=300
        if action=="RemoveExistingProducts":seq=1510
        add(table,(action,cond,seq))
cab.commit(db)
db.Commit()
del summary,db
verify=m.OpenDatabase(str(package),m.MSIDBOPEN_READONLY)
for table,n in [('File',len(files)),('Shortcut',1),('Media',1),('Icon',1),('Component',len(files))]:
    v=verify.OpenView('SELECT * FROM `'+table+'`')
    v.Execute(None)
    assert len(list(iter(v.Fetch,None)))==n
    v.Close()
print(package,package.stat().st_size,hashlib.sha256(package.read_bytes()).hexdigest())


