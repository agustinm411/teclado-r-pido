; Instalador de Relieve para Windows (Inno Setup 6).
;
; Pregunta el tipo de uso y configura el motor de base de datos:
;   - Personal:      SQLite (archivo local, sin servidor).
;   - Institucional: MariaDB (pide los datos de conexión del servidor).
; Muestra la licencia GNU GPL v2 y pide el dominio del servidor de IA (en
; blanco: sin funciones de IA).
; La elección se guarda en config.ini dentro de la carpeta de instalación.
;
; Se compila con construir.bat (cargo + ISCC).

#define NombreApp "Relieve Mecanografía"
#define NombreCorto "Relieve"
; La misma versión que el programa.
#define Version ReadIni(AddBackslash(SourcePath) + "..\..\Cargo.toml", "workspace.package", "version")
#if Version == ""
  #error No se pudo leer la version de Cargo.toml
#endif

[Setup]
; No cambiar: con otro identificador, una versión nueva no reconocería ni
; actualizaría la instalación existente.
AppId=Relieve
AppName={#NombreApp}
AppVersion={#Version}
AppPublisher=agustinm411
DefaultDirName={autopf}\{#NombreCorto}
LicenseFile=dist\LICENSE.txt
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

[Languages]
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"

[Files]
Source: "dist\*"; DestDir: "{app}"; Flags: recursesubdirs createallsubdirs ignoreversion

[Icons]
Name: "{group}\{#NombreApp}"; Filename: "{app}\{#NombreCorto}.exe"
Name: "{group}\Manual de Relieve"; Filename: "{app}\Manual.html"
Name: "{autodesktop}\{#NombreApp}"; Filename: "{app}\{#NombreCorto}.exe"; Tasks: iconoescritorio

[Tasks]
Name: "iconoescritorio"; Description: "Crear un icono en el escritorio"; GroupDescription: "Iconos adicionales:"

[Run]
; Al actualizar desde la aplicación, la vuelve a abrir sin permisos de administrador.
Filename: "{app}\{#NombreCorto}.exe"; Flags: nowait runasoriginaluser; Check: HayQueRelanzar

[Code]
function MultiByteToWideChar(CodePage: LongWord; Flags: LongWord;
  const Origen: AnsiString; LargoOrigen: Integer; Destino: String;
  LargoDestino: Integer): Integer;
  external 'MultiByteToWideChar@kernel32.dll stdcall';

var
  PaginaUso: TInputOptionWizardPage;
  PaginaBD: TInputQueryWizardPage;
  PaginaDominio: TInputQueryWizardPage;
  PaginaLicencia: TInputQueryWizardPage;
  { Valores de una instalación anterior y carpeta de la que se leyeron. }
  CarpetaLeida, UrlAnterior, RutaSqlite: String;

function HayQueRelanzar: Boolean;
begin
  Result := ExpandConstant('{param:RELANZAR|0}') = '1';
end;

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
  PaginaBD.Values[2] := 'relieve';
  PaginaBD.Values[3] := 'relieve';
  PaginaBD.Values[4] := 'relieve';

  PaginaDominio := CreateInputQueryPage(PaginaBD.ID,
    'Servidor de inteligencia artificial',
    'Dominio del servidor que genera ejercicios y mensajes con IA',
    'Déjelo en blanco si no usará las funciones de IA. Podrá añadirlo más ' +
    'adelante editando el archivo config.ini de la carpeta de instalación.');
  PaginaDominio.Add('Dominio (ejemplo: ia.su-dominio.com):', False);

  PaginaLicencia := CreateInputQueryPage(PaginaDominio.ID,
    'Licencia de IA de Relieve',
    'Activa los ejercicios con inteligencia artificial',
    'Escriba la licencia que recibió al adquirir Relieve (empieza por REL-). ' +
    'La recibirá el primer profesor (o usuario autónomo) que inicie sesión ' +
    'sin licencia propia. Puede dejarla en blanco: cada profesor puede ' +
    'introducir la suya desde el menú Opciones, Licencia de Relieve.');
  PaginaLicencia.Add('Licencia:', False);
  PaginaLicencia.Values[0] := '';
end;

{ Líneas del archivo, en UTF-8 con o sin marca inicial. Las funciones
  de Inno Setup para leer .ini lo tomarían por ANSI y estropearían una
  contraseña con eñe o tildes. }
procedure LeerUtf8(Archivo: String; Lineas: TStringList);
var
  Bytes: AnsiString;
  Texto: String;
  Largo: Integer;
begin
  Lineas.Clear;
  if not LoadStringFromFile(Archivo, Bytes) or (Length(Bytes) = 0) then
    Exit;
  { 8 = MB_ERR_INVALID_CHARS: devuelve 0 si no es UTF-8. }
  Largo := MultiByteToWideChar(65001, 8, Bytes, Length(Bytes), '', 0);
  if Largo > 0 then
  begin
    SetLength(Texto, Largo);
    MultiByteToWideChar(65001, 8, Bytes, Length(Bytes), Texto, Largo);
    if Ord(Texto[1]) = $FEFF then
      Delete(Texto, 1, 1);
  end
  else
    { Los instaladores antiguos escribían ANSI. }
    Texto := String(Bytes);
  Lineas.Text := Texto;
end;

function ValorAnterior(Lineas: TStringList; Seccion, Clave: String): String;
var
  I, P: Integer;
  Linea: String;
  Dentro: Boolean;
begin
  Result := '';
  Dentro := False;
  for I := 0 to Lineas.Count - 1 do
  begin
    Linea := Trim(Lineas[I]);
    if Pos('[', Linea) = 1 then
      Dentro := Pos('[' + Seccion + ']', Linea) = 1
    else if Dentro then
    begin
      P := Pos('=', Linea);
      if (P > 0) and (CompareText(Trim(Copy(Linea, 1, P - 1)), Clave) = 0) then
      begin
        Result := Trim(Copy(Linea, P + 1, Length(Linea)));
        Exit;
      end;
    end;
  end;
end;

{ Al reinstalar, propone el tipo de uso, los datos de MariaDB y los de IA que
  ya había. Así, aceptar todo o actualizar en silencio no cambia nada. }
procedure ProponerAnteriores;
var
  Licencia, Motor: String;
  Lineas: TStringList;
begin
  if CompareText(CarpetaLeida, WizardDirValue) = 0 then
    Exit;
  CarpetaLeida := WizardDirValue;
  Lineas := TStringList.Create;
  try
    LeerUtf8(AddBackslash(CarpetaLeida) + 'config.ini', Lineas);
    RutaSqlite := ValorAnterior(Lineas, 'base_de_datos', 'ruta');
    Motor := Lowercase(ValorAnterior(Lineas, 'base_de_datos', 'motor'));
    if Motor = 'sqlite' then
      PaginaUso.SelectedValueIndex := 0
    else if Motor = 'mariadb' then
    begin
      PaginaUso.SelectedValueIndex := 1;
      PaginaBD.Values[0] := ValorAnterior(Lineas, 'base_de_datos', 'host');
      PaginaBD.Values[1] := ValorAnterior(Lineas, 'base_de_datos', 'puerto');
      PaginaBD.Values[2] := ValorAnterior(Lineas, 'base_de_datos', 'usuario');
      PaginaBD.Values[3] := ValorAnterior(Lineas, 'base_de_datos', 'contrasena');
      PaginaBD.Values[4] := ValorAnterior(Lineas, 'base_de_datos', 'nombre');
    end;
    UrlAnterior := ValorAnterior(Lineas, 'ia', 'url');
    if UrlAnterior <> '' then
      PaginaDominio.Values[0] := UrlAnterior;
    Licencia := ValorAnterior(Lineas, 'ia', 'licencia');
    if Licencia <> '' then
      PaginaLicencia.Values[0] := Licencia;
  finally
    Lineas.Free;
  end;
end;

function EsAlfanumerico(C: Char): Boolean;
begin
  Result := ((C >= 'a') and (C <= 'z')) or ((C >= 'A') and (C <= 'Z')) or
            ((C >= '0') and (C <= '9'));
end;

{ Nombre con al menos un punto; ninguna parte vacía ni con guion en los extremos. }
function NombreValido(Nombre: String): Boolean;
var
  I: Integer;
  C, Previo: Char;
begin
  Result := False;
  if Pos('.', Nombre) = 0 then
    Exit;
  Previo := '.';
  for I := 1 to Length(Nombre) do
  begin
    C := Nombre[I];
    if C = '.' then
    begin
      if not EsAlfanumerico(Previo) then
        Exit;
    end
    else if C = '-' then
    begin
      if Previo = '.' then
        Exit;
    end
    else if not EsAlfanumerico(C) then
      Exit;
    Previo := C;
  end;
  Result := EsAlfanumerico(Previo);
end;

{ Dirección https:// del dominio escrito, vacía si no hay. Devuelve False si no
  es válido. La que ya estaba instalada se acepta tal cual. }
function LeerUrl(var Url: String): Boolean;
var
  Dominio, Nombre, Puerto, Ruta: String;
  I: Integer;
begin
  Dominio := Trim(PaginaDominio.Values[0]);
  Url := Dominio;
  Result := (Dominio = '') or (Dominio = UrlAnterior);
  if Result then
    Exit;

  if Pos('https://', Lowercase(Dominio)) = 1 then
    Delete(Dominio, 1, 8);
  while (Dominio <> '') and (Dominio[Length(Dominio)] = '/') do
    Delete(Dominio, Length(Dominio), 1);
  Url := 'https://' + Dominio;

  Nombre := Dominio;
  Ruta := '';
  I := Pos('/', Nombre);
  if I > 0 then
  begin
    Ruta := Copy(Nombre, I + 1, Length(Nombre));
    Nombre := Copy(Nombre, 1, I - 1);
  end;
  I := Pos(':', Nombre);
  if I > 0 then
  begin
    Puerto := Copy(Nombre, I + 1, Length(Nombre));
    Nombre := Copy(Nombre, 1, I - 1);
    if (Length(Puerto) < 1) or (Length(Puerto) > 5) then
      Exit;
    for I := 1 to Length(Puerto) do
      if (Puerto[I] < '0') or (Puerto[I] > '9') then
        Exit;
  end;
  for I := 1 to Length(Ruta) do
    if not EsAlfanumerico(Ruta[I]) and (Pos(Ruta[I], '._~/-') = 0) then
      Exit;
  Result := NombreValido(Nombre);
end;

function NextButtonClick(CurPageID: Integer): Boolean;
var
  Url: String;
begin
  Result := True;
  if (CurPageID = PaginaDominio.ID) and not LeerUrl(Url) then
  begin
    MsgBox('Dominio no válido. Escríbalo como ia.su-dominio.com o ' +
           'https://ia.su-dominio.com, o déjelo en blanco si no usará las ' +
           'funciones de IA.', mbError, MB_OK);
    WizardForm.ActiveControl := PaginaDominio.Edits[0];
    Result := False;
  end;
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
  if PageID = PaginaUso.ID then
    ProponerAnteriores;
  { La página de MariaDB solo aparece en el uso institucional, y la de la
    licencia de IA, si hay dominio. }
  Result := ((PageID = PaginaBD.ID) and PaginaUso.Values[0]) or
            ((PageID = PaginaLicencia.ID) and (Trim(PaginaDominio.Values[0]) = ''));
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
  Url: String;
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
      begin
        Config.Add('motor = sqlite');
        if RutaSqlite <> '' then
          Config.Add('ruta = ' + RutaSqlite);
      end;
      Config.Add('');
      Config.Add('; Funciones de inteligencia artificial (servidor de IA de Relieve).');
      Config.Add('[ia]');
      if LeerUrl(Url) and (Url <> '') then
        Config.Add('url = ' + Url)
      else
        Config.Add('; url = https://ia.su-dominio.com (sin ella, las funciones de IA están desactivadas)');
      if LicenciaNormalizada <> '' then
        Config.Add('licencia = ' + LicenciaNormalizada)
      else
        Config.Add('; licencia = REL-... (o introdúzcala desde el menú Opciones)');
      { La configuración anterior se conserva por si hay que recuperar algo. }
      if FileExists(ExpandConstant('{app}\config.ini')) then
        FileCopy(ExpandConstant('{app}\config.ini'),
                 ExpandConstant('{app}\config.ini.anterior'), False);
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
