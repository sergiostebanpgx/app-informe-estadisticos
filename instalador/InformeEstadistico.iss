; Instalador de Informe Estadístico (Inno Setup 6).
; Lo compila GitHub Actions al publicar una versión (etiqueta vX.Y.Z):
;   ISCC /DVersion=1.1.0 /DExe=..\dist\InformeEstadistico.exe instalador\InformeEstadistico.iss
; Instala por usuario (sin permisos de administrador) en %LOCALAPPDATA%\Programs\InformeEstadistico (ADR-005):
; así el programa puede actualizarse sin pedir permisos de administrador en cada versión.
; Los datos quedan en Documentos\Informe Estadistico: ni las actualizaciones ni la desinstalación los tocan.
; El formato oficial, la plantilla y los logos van dentro del programa, que los escribe si faltan.
; Volver a ejecutar el instalador de la misma versión repara la instalación; uno más nuevo la actualiza.
; El actualizador del programa lo ejecuta con /SILENT /SUPPRESSMSGBOXES /NORESTART /NOCANCEL /CLOSEAPPLICATIONS.

#ifndef Version
  #define Version "1.1.0"
#endif
; Versión numérica para los datos del archivo (sin sufijo preliminar: 1.2.0-beta.1 -> 1.2.0)
#if Pos("-", Version) > 0
  #define VersionNum Copy(Version, 1, Pos("-", Version) - 1)
#else
  #define VersionNum Version
#endif
#define IdApp "8B1F0C2E-5A3D-4C7E-9F21-6D4B2A9E1C53"
#ifndef Exe
  #define Exe "..\target\release\InformeEstadistico.exe"
#endif
#define Raiz ".."
; Compilado con el toolchain GNU, la ventana (WebView2) necesita WebView2Loader.dll junto al .exe; con MSVC (el de
; GitHub Actions) va dentro del ejecutable. Si está junto al .exe que se empaqueta, se incluye.
#define CarpetaExe ExtractFileDir(Exe)
#define Datos "{userdocs}\Informe Estadistico"
#define DatosAnterior "{userdocs}\Estadistico F-COL-31"

[Setup]
; Mismo AppId que la versión anterior (Estadístico F-COL-31): actualiza esa instalación
AppId={{{#IdApp}}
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
; Una sola instalación a la vez (también si el actualizador y la usuaria lo abren al mismo tiempo)
SetupMutex=InformeEstadisticoInstalador
; Datos del archivo del instalador (Propiedades → Detalles)
VersionInfoVersion={#VersionNum}
VersionInfoProductVersion={#VersionNum}
VersionInfoTextVersion={#Version}
VersionInfoProductTextVersion={#Version}
VersionInfoDescription=Instalador de Informe Estadístico
VersionInfoProductName=Informe Estadístico
VersionInfoCompany=Sergio Steban Parra Guarnizo
VersionInfoCopyright=© 2026 Sergio Steban Parra Guarnizo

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
Source: "{#Exe}"; DestDir: "{app}"; DestName: "InformeEstadistico.exe"; Flags: ignoreversion
Source: "{#CarpetaExe}\WebView2Loader.dll"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist
Source: "instalado.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\Informe Estadístico"; Filename: "{app}\InformeEstadistico.exe"; WorkingDir: "{app}"
Name: "{userprograms}\Carpeta de datos de Informe Estadístico"; Filename: "{code:CarpetaDatos}"
Name: "{userdesktop}\Informe Estadístico"; Filename: "{app}\InformeEstadistico.exe"; WorkingDir: "{app}"

[Run]
Filename: "{app}\InformeEstadistico.exe"; Description: "Abrir Informe Estadístico"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; Caché del programa (descargas del actualizador, respaldo y WebView2): nunca los datos de Documentos
Type: filesandordirs; Name: "{localappdata}\InformeEstadistico"
Type: files; Name: "{app}\InformeEstadistico.exe.anterior"
Type: files; Name: "{app}\InformeEstadistico.exe.nuevo"
Type: files; Name: "{app}\escritorio.txt"

[Code]
var
  PaginaDatos: TInputFileWizardPage;

{ Versión instalada (la que muestra Windows en Aplicaciones), o vacío si no hay instalación }
function VersionInstalada: String;
begin
  Result := '';
  RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{{#IdApp}}_is1', 'DisplayVersion', Result);
end;

{ Número de la posición I (0 = mayor) de una versión 1.2.3[-beta]; 0 si falta }
function ParteVersion(V: String; I: Integer): Integer;
var
  P: Integer;
begin
  P := Pos('-', V);
  if P > 0 then V := Copy(V, 1, P - 1);
  while I > 0 do
  begin
    P := Pos('.', V);
    if P = 0 then V := '' else V := Copy(V, P + 1, Length(V));
    I := I - 1;
  end;
  P := Pos('.', V);
  if P > 0 then V := Copy(V, 1, P - 1);
  Result := StrToIntDef(V, 0);
end;

{ -1, 0 o 1 según A sea menor, igual o mayor que B (mayor.menor.parche) }
function CompararVersiones(A, B: String): Integer;
var
  I: Integer;
begin
  Result := 0;
  for I := 0 to 2 do
    if Result = 0 then
    begin
      if ParteVersion(A, I) < ParteVersion(B, I) then Result := -1
      else if ParteVersion(A, I) > ParteVersion(B, I) then Result := 1;
    end;
end;

{ No instala una versión más antigua encima de una más nueva sin preguntar (en silencio, nunca) }
function InitializeSetup: Boolean;
var
  Instalada: String;
begin
  Result := True;
  Instalada := VersionInstalada;
  if (Instalada <> '') and (CompararVersiones('{#Version}', Instalada) < 0) then
  begin
    Log('Ya está instalada la versión ' + Instalada + ', más nueva que {#Version}.');
    if WizardSilent then
      Result := False
    else
      Result := MsgBox('Ya tiene instalada la versión ' + Instalada + ' de Informe Estadístico, que es más nueva que esta ({#Version}).' + #13#10#13#10 +
                       '¿Desea instalar la versión {#Version} de todos modos? Sus datos no cambian.', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES;
  end;
end;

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
