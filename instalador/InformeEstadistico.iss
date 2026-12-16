; Instalador de Informe Estadístico (Inno Setup 6).
; Lo compila GitHub Actions en cada publicación:
;   ISCC /DVersion=1.0.N /DExe=..\dist\InformeEstadistico.exe instalador\InformeEstadistico.iss
; Instala por usuario (sin permisos de administrador) en %LOCALAPPDATA%\Programs\InformeEstadistico.
; Los datos quedan en Documentos\Informe Estadistico: ni las actualizaciones ni la desinstalación los tocan.
; El formato oficial, la plantilla y los logos van dentro del programa, que los escribe si faltan.

#ifndef Version
  #define Version "1.0.0"
#endif
#ifndef Exe
  #define Exe "..\target\release\InformeEstadistico.exe"
#endif
#define Raiz ".."
#define Datos "{userdocs}\Informe Estadistico"
#define DatosAnterior "{userdocs}\Estadistico F-COL-31"

[Setup]
; Mismo AppId que la versión anterior (Estadístico F-COL-31): actualiza esa instalación
AppId={{8B1F0C2E-5A3D-4C7E-9F21-6D4B2A9E1C53}
AppName=Informe Estadístico
AppVersion={#Version}
AppVerName=Informe Estadístico {#Version}
AppPublisher=Sergio Steban Parra Guarnizo
AppPublisherURL=https://nemeziz.dev
AppSupportURL=https://sergiostebanpgx.nemeziz.dev
AppUpdatesURL=https://github.com/sergiostebanpgx/app-informe-estadisticos/releases
AppComments=Estadístico de matrículas F-COL-31 – Colegio Las Margaritas IED
DefaultDirName={localappdata}\Programs\InformeEstadistico
DisableDirPage=yes
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir={#Raiz}\dist
OutputBaseFilename=InformeEstadistico-instalador
SetupIconFile={#Raiz}\recursos\icono.ico
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\InformeEstadistico.exe
UninstallDisplayName=Informe Estadístico
CloseApplications=yes
RestartApplications=no
ShowLanguageDialog=no

[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[Dirs]
Name: "{#Datos}"; Flags: uninsneveruninstall

[InstallDelete]
; Restos del nombre anterior (Estadístico F-COL-31)
Type: files; Name: "{app}\EstadisticoF-COL-31.exe"
Type: files; Name: "{app}\EstadisticoF-COL-31.exe.anterior"
Type: files; Name: "{userprograms}\Estadístico F-COL-31.lnk"
Type: files; Name: "{userprograms}\Carpeta de datos del Estadístico F-COL-31.lnk"
Type: files; Name: "{userdesktop}\Estadístico F-COL-31.lnk"

[Files]
Source: "{#Exe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "instalado.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Informe Estadístico"; Filename: "{app}\InformeEstadistico.exe"; WorkingDir: "{app}"
Name: "{userprograms}\Carpeta de datos de Informe Estadístico"; Filename: "{code:CarpetaDatos}"
Name: "{userdesktop}\Informe Estadístico"; Filename: "{app}\InformeEstadistico.exe"; WorkingDir: "{app}"

[Run]
Filename: "{app}\InformeEstadistico.exe"; Description: "Abrir Informe Estadístico"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: files; Name: "{app}\InformeEstadistico.exe.anterior"
Type: files; Name: "{app}\InformeEstadistico.exe.nuevo"
Type: files; Name: "{app}\escritorio.txt"

[Code]
var
  PaginaDatos: TInputFileWizardPage;

{ La carpeta de datos del nombre anterior se sigue usando si existe y la nueva no (igual que el programa) }
function CarpetaDatos(Param: String): String;
begin
  if (not DirExists(ExpandConstant('{#Datos}\datos'))) and DirExists(ExpandConstant('{#DatosAnterior}\datos')) then
    Result := ExpandConstant('{#DatosAnterior}')
  else
    Result := ExpandConstant('{#Datos}');
end;

function BaseExistente: Boolean;
begin
  Result := FileExists(CarpetaDatos('') + '\datos\estadisticos.db');
end;

procedure InitializeWizard;
begin
  PaginaDatos := CreateInputFilePage(wpSelectTasks,
    'Datos de la versión anterior (opcional)',
    '¿Ya usaba la herramienta en este equipo?',
    'Si tenía la versión anterior en una carpeta, seleccione su base de datos: el archivo estadisticos.db que está dentro de la carpeta "datos". ' +
    'Se copiarán los datos y los reportes a Documentos\Informe Estadistico (la carpeta anterior no se modifica).' + #13#10#13#10 +
    'Si es la primera vez que la usa, deje el campo vacío y pulse Siguiente.');
  PaginaDatos.Add('Base de datos de la versión anterior (estadisticos.db):', 'Base de datos|estadisticos.db|Todos los archivos|*.*', '.db');
end;

function ShouldSkipPage(PageID: Integer): Boolean;
begin
  { Si ya hay datos en Documentos (reinstalación o actualización), no se ofrece importar }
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
      { ...\carpeta anterior\datos\estadisticos.db -> ...\carpeta anterior }
      Anterior := ExtractFileDir(ExtractFileDir(Archivo));
      Copiar(Anterior + '\datos', ExpandConstant('{#Datos}\datos'));
      Copiar(Anterior + '\reportes', ExpandConstant('{#Datos}\reportes'));
      Copiar(Anterior + '\plantilla', ExpandConstant('{#Datos}\plantilla'));
    end;
  end;
end;
