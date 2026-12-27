; Instalador de Relieve para Windows (Inno Setup 6).
;
; Pregunta el tipo de uso y configura el motor de base de datos:
;   - Personal:      SQLite (archivo local, sin servidor).
;   - Institucional: MariaDB (pide los datos de conexión del servidor).
; La elección se guarda en config.ini dentro de la carpeta de instalación.
;
; Se compila con construir.bat (cargo + ISCC).

#define NombreApp "Relieve Mecanografía"
#define NombreCorto "Relieve"
#define Version "2.0.0"

[Setup]
; AppId fijo con el valor del nombre anterior ("Casimiro Keyboard"): Inno Setup
; lo usaba por defecto como identificador, y cambiarlo haría que una versión
; nueva no reconociera ni actualizara la instalación existente.
AppId=Casimiro Keyboard
AppName={#NombreApp}
AppVersion={#Version}
AppPublisher=agustinm411
DefaultDirName={autopf}\{#NombreCorto}
DefaultGroupName={#NombreApp}
OutputDir=salida
OutputBaseFilename={#NombreCorto}-{#Version}-instalador
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
; Cierra la aplicación si está abierta, para poder sustituirla.
CloseApplications=yes
DisableProgramGroupPage=yes
; El grupo del menú Inicio toma el nombre nuevo al actualizar.
UsePreviousGroup=no

[Languages]
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"

[Files]
Source: "dist\*"; DestDir: "{app}"; Flags: recursesubdirs createallsubdirs ignoreversion

[InstallDelete]
; Restos de cuando la aplicación se llamaba "Casimiro Keyboard" y "Casimiro":
; los ejecutables viejos y sus accesos directos.
Type: files; Name: "{app}\CasimiroKeyboard.exe"
Type: files; Name: "{app}\Casimiro.exe"
Type: files; Name: "{autoprograms}\Casimiro Keyboard\Casimiro Keyboard.lnk"
Type: files; Name: "{autoprograms}\Casimiro Keyboard\Casimiro.lnk"
Type: dirifempty; Name: "{autoprograms}\Casimiro Keyboard"
Type: files; Name: "{autoprograms}\Casimiro\Casimiro Keyboard.lnk"
Type: files; Name: "{autoprograms}\Casimiro\Casimiro.lnk"
Type: dirifempty; Name: "{autoprograms}\Casimiro"
Type: files; Name: "{autodesktop}\Casimiro Keyboard.lnk"
Type: files; Name: "{autodesktop}\Casimiro.lnk"
; Biblioteca de la versión en Python.
Type: filesandordirs; Name: "{app}\_internal"

[Icons]
Name: "{group}\{#NombreApp}"; Filename: "{app}\{#NombreCorto}.exe"
Name: "{autodesktop}\{#NombreApp}"; Filename: "{app}\{#NombreCorto}.exe"; Tasks: iconoescritorio

[Tasks]
Name: "iconoescritorio"; Description: "Crear un icono en el escritorio"; GroupDescription: "Iconos adicionales:"

[Code]
var
  PaginaUso: TInputOptionWizardPage;
  PaginaBD: TInputQueryWizardPage;
  PaginaLicencia: TInputQueryWizardPage;

procedure InitializeWizard;
begin
  PaginaUso := CreateInputOptionPage(wpSelectDir,
    'Tipo de uso',
    '¿Cómo se usará Relieve en este equipo?',
    'La elección determina dónde se guardan los datos. Podrá cambiarla ' +
    'más adelante editando el archivo config.ini de la carpeta de instalación.',
    True, False);
  PaginaUso.Add('Personal: un solo equipo. Los datos se guardan en un ' +
    'archivo local (SQLite); no necesita servidor.');
  PaginaUso.Add('Institucional: aula o red. Los datos se guardan en un ' +
    'servidor MariaDB compartido.');
  PaginaUso.Values[0] := True;

  PaginaBD := CreateInputQueryPage(PaginaUso.ID,
    'Servidor MariaDB',
    'Datos de conexión del servidor de su institución',
    'Indique los datos que le proporcione la persona que administra el ' +
    'servidor. La base de datos se crea sola si el usuario tiene permiso.');
  PaginaBD.Add('Servidor:', False);
  PaginaBD.Add('Puerto:', False);
  PaginaBD.Add('Usuario:', False);
  PaginaBD.Add('Contraseña:', True);
  PaginaBD.Add('Base de datos:', False);
  PaginaBD.Values[0] := '127.0.0.1';
  PaginaBD.Values[1] := '3306';
  PaginaBD.Values[2] := 'casimiro';
  PaginaBD.Values[3] := 'casimiro';
  PaginaBD.Values[4] := 'casimiro';

  PaginaLicencia := CreateInputQueryPage(PaginaBD.ID,
    'Licencia de Relieve',
    'Activa los ejercicios con inteligencia artificial',
    'Escriba la licencia que recibió al adquirir Relieve (empieza por CAS-). ' +
    'La recibirá el primer profesor (o usuario autónomo) que inicie sesión ' +
    'sin licencia propia. Puede dejarla en blanco: cada profesor puede ' +
    'introducir la suya desde el menú Opciones, Licencia de Relieve.');
  PaginaLicencia.Add('Licencia:', False);
  PaginaLicencia.Values[0] := '';
end;

function LicenciaNormalizada: String;
var
  I: Integer;
  C: Char;
begin
  { Sin espacios y en mayúsculas, como la normaliza la aplicación. }
  Result := '';
  for I := 1 to Length(PaginaLicencia.Values[0]) do
  begin
    C := PaginaLicencia.Values[0][I];
    if (C <> ' ') and (C <> #9) then
      Result := Result + C;
  end;
  Result := Uppercase(Result);
end;

function ShouldSkipPage(PageID: Integer): Boolean;
begin
  { La página del servidor solo aparece en el uso institucional. }
  Result := (PageID = PaginaBD.ID) and PaginaUso.Values[0];
end;

function ListaAArreglo(Lista: TStringList): TArrayOfString;
var
  I: Integer;
begin
  SetArrayLength(Result, Lista.Count);
  for I := 0 to Lista.Count - 1 do
    Result[I] := Lista[I];
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Config: TStringList;
begin
  if CurStep = ssPostInstall then
  begin
    Config := TStringList.Create;
    try
      Config.Add('; Generado por el instalador de Relieve.');
      Config.Add('[base_de_datos]');
      if PaginaUso.Values[1] then
      begin
        Config.Add('motor = mariadb');
        Config.Add('host = ' + PaginaBD.Values[0]);
        Config.Add('puerto = ' + PaginaBD.Values[1]);
        Config.Add('usuario = ' + PaginaBD.Values[2]);
        Config.Add('contrasena = ' + PaginaBD.Values[3]);
        Config.Add('nombre = ' + PaginaBD.Values[4]);
      end
      else
        Config.Add('motor = sqlite');
      Config.Add('');
      Config.Add('; Funciones de inteligencia artificial (servidor de IA de Relieve).');
      Config.Add('[ia]');
      Config.Add('; url = https://servidor-de-ia (solo si se indica otro servidor)');
      if LicenciaNormalizada <> '' then
        Config.Add('licencia = ' + LicenciaNormalizada)
      else
        Config.Add('; licencia = CAS-... (o introdúzcala desde el menú Opciones)');
      { En UTF-8: SaveToFile escribe ANSI y la aplicación lee UTF-8, así que
        una contraseña con eñe o tildes se leía mal. }
      if not SaveStringsToUTF8File(ExpandConstant('{app}\config.ini'),
                                   ListaAArreglo(Config), False) then
        MsgBox('No se pudo guardar config.ini.', mbError, MB_OK);
    finally
      Config.Free;
    end;
  end;
end;
