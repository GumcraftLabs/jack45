//! Instalación y desinstalación para la persona usuaria actual, sin permisos
//! de administrador: copia el ejecutable a su carpeta de programas y crea los
//! accesos directos con el ícono de Jack45. Desinstalar deshace lo mismo.
//!
//! | | Linux | Windows |
//! | --- | --- | --- |
//! | Programa | `~/.local/bin/jack45` | `%LOCALAPPDATA%\Programs\Jack45\jack45.exe` |
//! | Ícono | `~/.local/share/icons/hicolor/256x256/apps/jack45.png` | Incrustado en el `.exe` (`build.rs`) |
//! | Menú | `~/.local/share/applications/jack45.desktop` | `Menú Inicio\Programas\Jack45.lnk` |
//! | Escritorio | `<Escritorio>/jack45.desktop` | `<Escritorio>\Jack45.lnk` |
//! | Licencias | `~/.local/share/doc/jack45/LICENCIAS.txt` | `%LOCALAPPDATA%\Programs\Jack45\LICENCIAS.txt` |
//! | Desinstalar | Acción del lanzador | `HKCU\…\Uninstall\Jack45` («Aplicaciones instaladas») |
//!
//! La configuración y los secretos no van en el ejecutable: quedan en el
//! archivo de configuración y en el llavero, donde los lee la app.

use std::fs;
use std::path::{Path, PathBuf};

use crate::config::Paths;

/// Dónde quedará cada cosa. Se calcula antes de instalar para mostrarlo.
#[derive(Debug, Clone)]
pub struct Plan {
    pub exe: PathBuf,
    /// Licencias de Jack45 y de terceros (`legal.rs`).
    pub licenses: PathBuf,
    /// PNG del ícono. Solo Linux lo usa: en Windows va dentro del `.exe`.
    pub icon: Option<PathBuf>,
    pub menu: Option<PathBuf>,
    pub desktop: Option<PathBuf>,
    /// Clave de `HKCU` que muestra Jack45 en «Aplicaciones instaladas».
    #[cfg(windows)]
    pub registry: String,
}

#[derive(Debug, Clone)]
pub struct Report {
    pub exe: PathBuf,
    pub shortcuts: Vec<PathBuf>,
    /// Algo que la persona tiene que hacer a mano, si hace falta.
    pub note: Option<&'static str>,
}

/// Resultado de desinstalar. Cada paso se intenta aunque falle otro.
#[derive(Debug, Clone, Default)]
pub struct Removed {
    /// Lo que no se pudo borrar, en frases para mostrar.
    pub problems: Vec<String>,
    /// El programa, si es este mismo y el sistema no deja borrarlo mientras
    /// está abierto (Windows): ver `delete_after_exit`.
    pub on_close: Option<PathBuf>,
}

impl Removed {
    fn file(&mut self, path: &Path) {
        self.check(path, fs::remove_file(path));
    }

    fn dir(&mut self, path: &Path) {
        self.check(path, fs::remove_dir_all(path));
    }

    fn check(&mut self, path: &Path, r: std::io::Result<()>) {
        if let Err(e) = r
            && e.kind() != std::io::ErrorKind::NotFound
        {
            self.problems
                .push(format!("No pude borrar {} ({e}).", path.display()));
        }
    }
}

/// Rutas de instalación de esta plataforma.
pub fn plan() -> Result<Plan, String> {
    platform::plan()
}

/// Copia este ejecutable a `plan.exe` y crea los accesos directos pedidos.
/// Bloqueante: llamarla con `spawn_blocking`.
pub fn install(plan: &Plan, desktop: bool, menu: bool) -> Result<Report, String> {
    let source = std::env::current_exe()
        .map_err(|e| format!("no encuentro el ejecutable del asistente ({e})"))?;
    install_from(&source, plan, desktop, menu)
}

fn install_from(source: &Path, plan: &Plan, desktop: bool, menu: bool) -> Result<Report, String> {
    copy_exe(source, &plan.exe)?;
    crate::legal::write(&plan.licenses)?;
    platform::shortcuts(plan, desktop, menu)
}

/// Este programa es el que dejó el asistente.
pub fn is_installed() -> bool {
    match (std::env::current_exe(), plan()) {
        (Ok(exe), Ok(plan)) => same_file(&exe, &plan.exe),
        _ => false,
    }
}

/// Borra lo que creó `install` y, con `data`, también lo que Jack45 guardó en
/// sus carpetas. Los secretos del llavero van aparte (`app/uninstall.rs`).
/// Solo borra rutas conocidas; una carpeta, solo si quedó vacía. Bloqueante.
pub fn uninstall(plan: &Plan, data: Option<&Paths>) -> Removed {
    let mut removed = Removed::default();
    for path in [&plan.desktop, &plan.menu, &plan.icon]
        .into_iter()
        .flatten()
    {
        removed.file(path);
    }
    removed.file(&plan.licenses);
    if let Err(e) = platform::unregister(plan) {
        removed.problems.push(e);
    }
    if let Some(p) = data {
        for path in [&p.config_file, &p.dj_memory] {
            removed.file(path);
            // Lo que deja una escritura interrumpida.
            if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                removed.file(&path.with_extension(format!("{ext}.tmp")));
            }
        }
        for path in [&p.soloist_data, &p.soloist_cache] {
            removed.dir(path);
        }
        for path in [&p.config_file, &p.dj_memory, &p.soloist_cache] {
            prune(path);
        }
    }
    let running = std::env::current_exe().is_ok_and(|exe| same_file(&exe, &plan.exe));
    if cfg!(windows) && running {
        removed.on_close = Some(plan.exe.clone());
    } else {
        removed.file(&plan.exe);
    }
    prune(&plan.licenses);
    removed
}

/// Borra las carpetas vacías que contenían `path`, hasta la de Jack45 y no más
/// arriba. `remove_dir` falla si queda algo dentro, y ahí se detiene.
fn prune(path: &Path) {
    let ours = |d: &Path| {
        d.file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("jack45"))
    };
    let parents = || path.ancestors().skip(1);
    if !parents().any(ours) {
        return;
    }
    for dir in parents() {
        if fs::remove_dir(dir).is_err() || ours(dir) {
            break;
        }
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    matches!((fs::canonicalize(a), fs::canonicalize(b)), (Ok(a), Ok(b)) if a == b)
}

/// Abre un programa en un proceso aparte.
pub fn launch(exe: &Path, args: &[&str]) -> Result<(), String> {
    std::process::Command::new(exe)
        .args(args)
        .spawn()
        .map(drop)
        .map_err(|e| format!("no pude abrir {} ({e})", exe.display()))
}

fn copy_exe(source: &Path, target: &Path) -> Result<(), String> {
    // Si el asistente ya es el programa instalado, no hay nada que copiar.
    if same_file(source, target) {
        return Ok(());
    }
    let dir = target
        .parent()
        .ok_or_else(|| format!("ruta de instalación inválida: {}", target.display()))?;
    fs::create_dir_all(dir).map_err(|e| format!("no pude crear {} ({e})", dir.display()))?;
    // Se copia a un archivo temporal y se renombra: así un programa abierto
    // en Linux no bloquea la copia, y nunca queda un ejecutable a medias.
    let tmp = target.with_extension("new");
    fs::copy(source, &tmp).map_err(|e| format!("no pude copiar el programa ({e})"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("no pude marcar el programa como ejecutable ({e})"))?;
    }
    fs::rename(&tmp, target).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("no pude reemplazar el programa; si Jack45 está abierto, ciérralo y vuelve a intentarlo ({e})")
    })
}

/// Pide borrar `exe` y su carpeta, si queda vacía, cuando este programa ya se
/// haya cerrado: Windows no permite borrar un programa abierto.
#[cfg(windows)]
pub fn delete_after_exit(exe: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    // Las rutas van en variables de entorno, así ningún carácter suyo se lee
    // como parte de la orden. `ping` es la espera: 2 s y, si hace falta, 5 más.
    // Con `/S`, `cmd` quita solo las comillas de los extremos. Sin ellas
    // quitaría la primera y la última de las rutas, y no borraría nada.
    const SCRIPT: &str = concat!(
        r#"/D /S /C ""%SystemRoot%\System32\ping.exe" -n 3 127.0.0.1"#,
        r#" & del /F /Q "%JACK45_EXE%""#,
        r#" & (if exist "%JACK45_EXE%" ("%SystemRoot%\System32\ping.exe" -n 6 127.0.0.1 & del /F /Q "%JACK45_EXE%"))"#,
        r#" & rmdir "%JACK45_DIR%"""#,
    );
    let system = std::env::var_os("SystemRoot").ok_or("no encuentro la carpeta de Windows")?;
    let dir = exe
        .parent()
        .ok_or_else(|| format!("ruta inválida: {}", exe.display()))?;
    std::process::Command::new(Path::new(&system).join("System32").join("cmd.exe"))
        .raw_arg(SCRIPT)
        .env("JACK45_EXE", exe)
        .env("JACK45_DIR", dir)
        .current_dir(std::env::temp_dir())
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(drop)
        .map_err(|e| format!("no pude programar el borrado de {} ({e})", exe.display()))
}

/// Fuera de Windows el programa se borra al desinstalar, aunque esté abierto.
#[cfg(not(windows))]
pub fn delete_after_exit(_: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(all(unix, not(target_os = "macos")))]
mod platform {
    use std::fs;
    use std::path::Path;

    use directories::{BaseDirs, UserDirs};

    use super::{Plan, Report};

    pub fn plan() -> Result<Plan, String> {
        let base = BaseDirs::new().ok_or("no encuentro tu carpeta personal")?;
        let exe = base
            .executable_dir()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| base.data_local_dir().join("jack45").join("bin"))
            .join("jack45");
        let data = base.data_dir();
        Ok(Plan {
            exe,
            licenses: crate::legal::path()?,
            icon: Some(data.join("icons/hicolor/256x256/apps/jack45.png")),
            menu: Some(data.join("applications/jack45.desktop")),
            desktop: UserDirs::new()
                .and_then(|u| u.desktop_dir().map(Path::to_path_buf))
                .map(|d| d.join("jack45.desktop")),
        })
    }

    pub fn shortcuts(plan: &Plan, desktop: bool, menu: bool) -> Result<Report, String> {
        if let Some(icon) = &plan.icon {
            let png = crate::icon::png(256).ok_or("no pude preparar el ícono")?;
            write(icon, &png)?;
        }
        let entry = desktop_entry(&plan.exe, plan.icon.as_deref());
        let mut report = Report {
            exe: plan.exe.clone(),
            shortcuts: Vec::new(),
            note: None,
        };
        if let (true, Some(path)) = (menu, &plan.menu) {
            write(path, entry.as_bytes())?;
            report.shortcuts.push(path.clone());
        }
        if let (true, Some(path)) = (desktop, &plan.desktop) {
            write(path, entry.as_bytes())?;
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(path, fs::Permissions::from_mode(0o755))
                .map_err(|e| format!("no pude preparar el acceso directo ({e})"))?;
            // GNOME solo abre lanzadores del Escritorio marcados como confiables.
            if !trust(path) {
                report.note = Some(
                    "Si el Escritorio lo pide, haz clic derecho en Jack45 y elige «Permitir lanzar».",
                );
            }
            report.shortcuts.push(path.clone());
        }
        Ok(report)
    }

    /// En Linux no hay un registro de programas: basta con el lanzador.
    pub fn unregister(_: &Plan) -> Result<(), String> {
        Ok(())
    }

    fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)
                .map_err(|e| format!("no pude crear {} ({e})", dir.display()))?;
        }
        fs::write(path, bytes).map_err(|e| format!("no pude escribir {} ({e})", path.display()))
    }

    fn trust(path: &Path) -> bool {
        std::process::Command::new("gio")
            .arg("set")
            .arg(path)
            .args(["metadata::trusted", "true"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }

    /// Entrada de escritorio (Desktop Entry Specification 1.5).
    pub fn desktop_entry(exe: &Path, icon: Option<&Path>) -> String {
        let mut s = String::from(
            "[Desktop Entry]\n\
             Type=Application\n\
             Version=1.5\n\
             Name=Jack45\n\
             GenericName=Cliente de Spotify\n\
             Comment=Cliente de escritorio para Spotify\n",
        );
        let exec = escape(&quote(&exe.to_string_lossy()));
        s.push_str(&format!("Exec={exec}\n"));
        if let Some(icon) = icon {
            s.push_str(&format!("Icon={}\n", escape(&icon.to_string_lossy())));
        }
        s.push_str(
            "Terminal=false\n\
             Categories=AudioVideo;Audio;Player;\n\
             StartupWMClass=jack45\n\
             Actions=desinstalar;\n",
        );
        s.push_str(&format!(
            "\n[Desktop Action desinstalar]\nName=Desinstalar Jack45\nExec={exec} --uninstall\n"
        ));
        s
    }

    /// Comillas del campo Exec: se escapan `"`, `` ` ``, `$` y `\`, y `%`
    /// se duplica porque introduce códigos de campo.
    fn quote(arg: &str) -> String {
        let mut q = String::from('"');
        for c in arg.chars() {
            match c {
                '"' | '`' | '$' | '\\' => {
                    q.push('\\');
                    q.push(c);
                }
                '%' => q.push_str("%%"),
                _ => q.push(c),
            }
        }
        q.push('"');
        q
    }

    /// Escape general de valores de texto; se aplica después de las comillas.
    fn escape(value: &str) -> String {
        value
            .replace('\\', "\\\\")
            .replace('\n', "\\n")
            .replace('\t', "\\t")
            .replace('\r', "\\r")
    }

    #[cfg(test)]
    pub fn test_plan(root: &Path) -> Plan {
        Plan {
            exe: root.join("bin/jack45"),
            licenses: root.join("doc/jack45/LICENCIAS.txt"),
            icon: Some(root.join("icons/jack45.png")),
            menu: Some(root.join("applications/jack45.desktop")),
            desktop: Some(root.join("Escritorio/jack45.desktop")),
        }
    }
}

#[cfg(windows)]
mod platform {
    use std::fs;
    use std::path::Path;

    use directories::{BaseDirs, UserDirs};
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    use super::{Plan, Report};

    pub fn plan() -> Result<Plan, String> {
        let base = BaseDirs::new().ok_or("no encuentro tu carpeta de usuario")?;
        Ok(Plan {
            exe: base
                .data_local_dir()
                .join("Programs")
                .join("Jack45")
                .join("jack45.exe"),
            licenses: crate::legal::path()?,
            icon: None,
            menu: Some(
                base.data_dir()
                    .join("Microsoft")
                    .join("Windows")
                    .join("Start Menu")
                    .join("Programs")
                    .join("Jack45.lnk"),
            ),
            desktop: UserDirs::new()
                .and_then(|u| u.desktop_dir().map(Path::to_path_buf))
                .map(|d| d.join("Jack45.lnk")),
            registry: r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Jack45".into(),
        })
    }

    /// Muestra Jack45 en «Aplicaciones instaladas», con su desinstalador.
    fn register(plan: &Plan) -> std::io::Result<()> {
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(&plan.registry)?;
        let exe = plan.exe.display().to_string();
        let kb = fs::metadata(&plan.exe)?.len() / 1024;
        key.set_value("DisplayName", &"Jack45")?;
        key.set_value("DisplayVersion", &env!("CARGO_PKG_VERSION"))?;
        key.set_value("Publisher", &"Gumcraft Labs")?;
        key.set_value("DisplayIcon", &exe)?;
        key.set_value("UninstallString", &format!("\"{exe}\" --uninstall"))?;
        key.set_value("EstimatedSize", &u32::try_from(kb).unwrap_or(u32::MAX))?;
        key.set_value("NoModify", &1u32)?;
        key.set_value("NoRepair", &1u32)
    }

    pub fn unregister(plan: &Plan) -> Result<(), String> {
        match RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(&plan.registry) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!(
                "No pude quitar Jack45 de «Aplicaciones instaladas» ({e})."
            )),
            _ => Ok(()),
        }
    }

    pub fn shortcuts(plan: &Plan, desktop: bool, menu: bool) -> Result<Report, String> {
        let mut report = Report {
            exe: plan.exe.clone(),
            shortcuts: Vec::new(),
            note: None,
        };
        for (wanted, path) in [(desktop, &plan.desktop), (menu, &plan.menu)] {
            let (true, Some(path)) = (wanted, path) else {
                continue;
            };
            if let Some(dir) = path.parent() {
                fs::create_dir_all(dir)
                    .map_err(|e| format!("no pude crear {} ({e})", dir.display()))?;
            }
            let mut link = mslnk::ShellLink::new(&plan.exe)
                .map_err(|e| format!("no pude preparar el acceso directo ({e})"))?;
            // El ícono es el que build.rs incrustó en el .exe.
            link.set_icon_location(Some(plan.exe.display().to_string()));
            link.set_name(Some("Cliente de escritorio para Spotify".into()));
            link.create_lnk(path)
                .map_err(|e| format!("no pude crear {} ({e})", path.display()))?;
            report.shortcuts.push(path.clone());
        }
        // Sin esto Jack45 igual funciona, y se desinstala desde Ajustes.
        if let Err(e) = register(plan) {
            tracing::warn!("no se pudo registrar el desinstalador: {e}");
            report.note = Some(
                "Jack45 no aparecerá en «Aplicaciones instaladas». Para quitarlo, usa Ajustes.",
            );
        }
        Ok(report)
    }

    #[cfg(test)]
    pub fn test_plan(root: &Path) -> Plan {
        let tag = root.file_name().map(|n| n.to_string_lossy().into_owned());
        Plan {
            exe: root.join("Jack45").join("jack45.exe"),
            licenses: root.join("Jack45").join("LICENCIAS.txt"),
            icon: None,
            menu: Some(root.join("Menu").join("Jack45.lnk")),
            desktop: Some(root.join("Escritorio").join("Jack45.lnk")),
            registry: format!(r"Software\Jack45-pruebas\{}", tag.unwrap_or_default()),
        }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::{Plan, Report};

    pub fn plan() -> Result<Plan, String> {
        Err("En macOS el asistente todavía no crea accesos directos.".into())
    }

    pub fn shortcuts(_: &Plan, _: bool, _: bool) -> Result<Report, String> {
        Err("En macOS el asistente todavía no crea accesos directos.".into())
    }

    pub fn unregister(_: &Plan) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
#[cfg(not(target_os = "macos"))]
mod tests {
    #[cfg(unix)]
    use super::platform::desktop_entry;
    use super::platform::test_plan;
    use super::*;

    fn temp_root(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!("jack45-{tag}-{}-{nanos}", std::process::id()))
    }

    /// Instala un archivo chico como si fuera el programa: el de pruebas pesa
    /// cientos de MB y copiarlo es lento.
    fn install_small(
        root: &Path,
        plan: &Plan,
        desktop: bool,
        menu: bool,
    ) -> Result<Report, String> {
        let source = root.join("asistente");
        fs::create_dir_all(root).map_err(|e| e.to_string())?;
        fs::write(&source, "programa").map_err(|e| e.to_string())?;
        install_from(&source, plan, desktop, menu)
    }

    #[cfg(unix)]
    #[test]
    fn desktop_entry_quotes_and_escapes_exec() {
        let e = desktop_entry(
            Path::new("/home/ana/Mis cosas/50% $HOME/jack45"),
            Some(Path::new("/i/jack45.png")),
        );
        assert!(e.starts_with("[Desktop Entry]\nType=Application\n"));
        assert!(e.contains("Exec=\"/home/ana/Mis cosas/50%% \\\\$HOME/jack45\"\n"));
        assert!(e.contains("Icon=/i/jack45.png\n"));
        assert!(e.contains("\nActions=desinstalar;\n\n[Desktop Action desinstalar]\n"));
        assert!(e.ends_with("jack45\" --uninstall\n"));
        assert!(e.contains("StartupWMClass=jack45\n"));
        assert!(!e.contains("Terminal=true"));
    }

    #[cfg(unix)]
    #[test]
    fn installs_program_icon_and_shortcuts() {
        use std::os::unix::fs::PermissionsExt;
        let root = temp_root("install");
        let plan = test_plan(&root);
        let report = install_small(&root, &plan, true, true).expect("instala");

        let mode = fs::metadata(&plan.exe)
            .expect("programa")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o755);
        assert!(!plan.exe.with_extension("new").exists());
        let png = fs::read(plan.icon.as_ref().expect("ícono")).expect("png");
        assert_eq!(&png[1..4], b"PNG");
        let licenses = fs::read_to_string(&plan.licenses).expect("licencias");
        assert!(licenses.contains("AVISOS DE TERCEROS"));
        assert_eq!(report.shortcuts.len(), 2);
        for link in &report.shortcuts {
            let text = fs::read_to_string(link).expect("acceso directo");
            assert!(text.contains(&format!("Exec=\"{}\"", plan.exe.display())));
        }

        // Instalar de nuevo reemplaza sin errores (actualización).
        install_small(&root, &plan, false, false).expect("reinstala");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn only_requested_shortcuts_are_created() {
        let root = temp_root("partial");
        let plan = test_plan(&root);
        let report = install_small(&root, &plan, false, true).expect("instala");
        assert_eq!(report.shortcuts, vec![plan.menu.clone().expect("menú")]);
        assert!(!plan.desktop.as_ref().expect("escritorio").exists());
        // En Windows, instalar también escribe en el registro.
        let removed = uninstall(&plan, None);
        assert_eq!(removed.problems, Vec::<String>::new());
        let _ = fs::remove_dir_all(&root);
    }

    fn write_data(paths: &Paths) {
        for file in [
            &paths.config_file,
            &paths.dj_memory,
            &paths.soloist_data.join("vinculo"),
            &paths.soloist_cache.join("audio"),
        ] {
            fs::create_dir_all(file.parent().expect("carpeta")).expect("crea");
            fs::write(file, "x").expect("escribe");
        }
    }

    #[test]
    fn uninstalling_removes_everything_it_installed_and_the_data() {
        let root = temp_root("quitar");
        let (plan, paths) = (test_plan(&root), Paths::under(&root));
        install_small(&root, &plan, true, true).expect("instala");
        write_data(&paths);
        // Lo ajeno que comparta carpeta se queda.
        let neighbor = plan.menu.as_ref().expect("menú").with_file_name("otra");
        fs::write(&neighbor, "x").expect("escribe");

        let removed = uninstall(&plan, Some(&paths));
        assert_eq!(removed.problems, Vec::<String>::new());
        assert_eq!(removed.on_close, None, "el programa no es esta prueba");
        for path in [&plan.exe, &plan.licenses].into_iter().chain(
            [&plan.icon, &plan.menu, &plan.desktop]
                .into_iter()
                .flatten(),
        ) {
            assert!(!path.exists(), "quedó {}", path.display());
        }
        for dir in ["config/jack45", "data/jack45", "cache/jack45"] {
            assert!(!root.join(dir).exists(), "quedó {dir}");
        }
        assert!(root.join("config").exists(), "no borra fuera de Jack45");
        assert!(!plan.licenses.parent().expect("carpeta").exists());
        assert!(neighbor.exists());

        // Repetirlo no es un error.
        assert!(uninstall(&plan, Some(&paths)).problems.is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn uninstalling_can_keep_the_data() {
        let root = temp_root("conservar");
        let (plan, paths) = (test_plan(&root), Paths::under(&root));
        install_small(&root, &plan, false, false).expect("instala");
        write_data(&paths);
        assert!(uninstall(&plan, None).problems.is_empty());
        assert!(!plan.exe.exists());
        assert!(paths.config_file.exists() && paths.dj_memory.exists());
        assert!(paths.soloist_data.join("vinculo").exists());
        let _ = fs::remove_dir_all(&root);
    }

    /// El borrado que Windows hace después de cerrar, con un archivo cualquiera
    /// y una ruta con caracteres que `cmd` podría interpretar.
    #[cfg(windows)]
    #[test]
    fn windows_deletes_the_program_after_exit() {
        let root = temp_root("cierre");
        let dir = root.join("a & b (100%) ñ");
        let exe = dir.join("jack45.exe");
        fs::create_dir_all(&dir).expect("crea");
        fs::write(&exe, "x").expect("escribe");
        delete_after_exit(&exe).expect("programa el borrado");
        assert!(disappears(&dir));
        let _ = fs::remove_dir_all(&root);
    }

    /// Lo mismo con el programa todavía abierto en el primer intento. Hace de
    /// programa una copia de `cmd`, que se cierra sola a los 4 s.
    #[cfg(windows)]
    #[test]
    fn windows_waits_for_the_program_to_close() {
        let root = temp_root("abierto");
        let dir = root.join("Jack45");
        let exe = dir.join("jack45.exe");
        fs::create_dir_all(&dir).expect("crea");
        let system = std::env::var_os("SystemRoot").expect("carpeta de Windows");
        fs::copy(Path::new(&system).join("System32").join("cmd.exe"), &exe).expect("copia");
        let mut program = std::process::Command::new(&exe)
            .args(["/D", "/C", "ping -n 5 127.0.0.1 >nul"])
            .spawn()
            .expect("abre el programa");
        assert!(fs::remove_file(&exe).is_err(), "abierto no se puede borrar");
        delete_after_exit(&exe).expect("programa el borrado");
        assert!(program.wait().expect("se cierra").success());
        assert!(disappears(&dir));
        let _ = fs::remove_dir_all(&root);
    }

    /// Espera hasta 30 s a que `dir` ya no exista.
    #[cfg(windows)]
    fn disappears(dir: &Path) -> bool {
        let start = std::time::Instant::now();
        while dir.exists() && start.elapsed().as_secs() < 30 {
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        !dir.exists()
    }
}
