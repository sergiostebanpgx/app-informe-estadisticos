; Instalador del Estadístico F-COL-31 (Inno Setup 6).
; Lo compila GitHub Actions en cada publicación:
;   ISCC /DVersion=2.0.N /DExe=..\dist\EstadisticoF-COL-31.exe instalador\EstadisticoF-COL-31.iss
; Instala por usuario (sin permisos de administrador) en %LOCALAPPDATA%\Programs\EstadisticoF-COL-31.
; Los datos quedan en Documentos\Estadistico F-COL-31: ni las actualizaciones ni la desinstalación los tocan.

#ifndef Version
  #define Version "2.0.0"
#endif
#ifndef Exe
  #define Exe "..\target\release\EstadisticoF-COL-31.exe"
#endif
#define Raiz ".."
#define Datos "{userdocs}\Estadistico F-COL-31"

[Setup]
AppId={{8B1F0C2E-5A3D-4C7E-9F21-6D4B2A9E1C53}
AppName=Estadístico F-COL-31
AppVersion={#Version}
AppVerName=Estadístico F-COL-31 {#Version}
AppPublisher=Colegio Las Margaritas IED
DefaultDirName={localappdata}\Programs\EstadisticoF-COL-31
DisableDirPage=yes
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir={#Raiz}\dist
OutputBaseFilename=EstadisticoF-COL-31-instalador
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\EstadisticoF-COL-31.exe
UninstallDisplayName=Estadístico F-COL-31
CloseApplications=yes
RestartApplications=no
ShowLanguageDialog=no

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[Tasks]
Name: "escritorio"; Description: "Crear un acceso directo en el escritorio"

[Dirs]
Name: "{#Datos}"; Flags: uninsneveruninstall

[Files]
Source: "{#Exe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "instalado.txt"; DestDir: "{app}"; Flags: ignoreversion
; Formato oficial y plantilla de trabajo: solo si no existen (nunca se reemplazan los del colegio)
Source: "{#Raiz}\F-COL-31_FORMATO_ESTADISTICO_MATRICULAS_COLEGIOS_V3_REVISADO.xlsx"; DestDir: "{#Datos}"; Flags: onlyifdoesntexist uninsneveruninstall
Source: "{#Raiz}\plantilla\F-COL-31_V3_plantilla_limpia.xlsx"; DestDir: "{#Datos}\plantilla"; Flags: onlyifdoesntexist uninsneveruninstall
Source: "{#Raiz}\plantilla\logos\*"; DestDir: "{#Datos}\plantilla\logos"; Flags: onlyifdoesntexist uninsneveruninstall

[Icons]
Name: "{userprograms}\Estadístico F-COL-31"; Filename: "{app}\EstadisticoF-COL-31.exe"; WorkingDir: "{app}"
Name: "{userprograms}\Carpeta de datos del Estadístico F-COL-31"; Filename: "{#Datos}"
Name: "{userdesktop}\Estadístico F-COL-31"; Filename: "{app}\EstadisticoF-COL-31.exe"; WorkingDir: "{app}"; Tasks: escritorio

[Run]
Filename: "{app}\EstadisticoF-COL-31.exe"; Description: "Abrir el Estadístico F-COL-31"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: files; Name: "{app}\EstadisticoF-COL-31.exe.anterior"
Type: files; Name: "{app}\EstadisticoF-COL-31.exe.nuevo"

[Code]
var
  PaginaDatos: TInputFileWizardPage;

function BaseExistente: Boolean;
begin
  Result := FileExists(ExpandConstant('{#Datos}\datos\estadisticos.db'));
end;

procedure InitializeWizard;
begin
  PaginaDatos := CreateInputFileWizardPage(wpSelectTasks,
    'Datos de la versión anterior (opcional)',
    '¿Ya usaba la herramienta en este equipo?',
    'Si tenía la versión anterior en una carpeta, seleccione su base de datos: el archivo estadisticos.db que está dentro de la carpeta "datos". ' +
    'Se copiarán los datos y los reportes a Documentos\Estadistico F-COL-31 (la carpeta anterior no se modifica).' + #13#10#13#10 +
    'Si es la primera vez que la usa, deje el campo vacío y pulse Siguiente.');
  PaginaDatos.Add('Base de datos de la versión anterior (estadisticos.db):', 'Base de datos|estadisticos.db|Todos los archivos|*.*', '.db');
end;

function ShouldSkipPage(PageID: Integer): Boolean;
begin
  // Si ya hay datos en Documentos (reinstalación), no se ofrece importar
  Result := (PageID = PaginaDatos.ID) and BaseExistente;
end;

function NextButtonClick(CurPageID: Integer): Boolean;
var
  Archivo: String;
begin
  Result := True;
  if CurPageID = PaginaDatos.ID then
  begin
    Archivo := Trim(PaginaDatos.Values[0]);
    if (Archivo <> '') and (not FileExists(Archivo) or (CompareText(ExtractFileName(Archivo), 'estadisticos.db') <> 0)) then
    begin
      MsgBox('Seleccione el archivo estadisticos.db de la carpeta "datos" de la versión anterior, o deje el campo vacío.', mbError, MB_OK);
      Result := False;
    end;
  end;
end;

procedure Copiar(Origen, Destino: String);
var
  Codigo: Integer;
begin
  if DirExists(Origen) then
    Exec(ExpandConstant('{sys}\robocopy.exe'), '"' + Origen + '" "' + Destino + '" /E /R:1 /W:1 /NFL /NDL /NJH /NJS',
         '', SW_HIDE, ewWaitUntilTerminated, Codigo);
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Archivo, Anterior: String;
begin
  if CurStep = ssPostInstall then
  begin
    Archivo := Trim(PaginaDatos.Values[0]);
    if (Archivo <> '') and FileExists(Archivo) and not BaseExistente then
    begin
      // ...\carpeta anterior\datos\estadisticos.db -> ...\carpeta anterior
      Anterior := ExtractFileDir(ExtractFileDir(Archivo));
      Copiar(Anterior + '\datos', ExpandConstant('{#Datos}\datos'));
      Copiar(Anterior + '\reportes', ExpandConstant('{#Datos}\reportes'));
      Copiar(Anterior + '\plantilla', ExpandConstant('{#Datos}\plantilla'));
    end;
  end;
end;
