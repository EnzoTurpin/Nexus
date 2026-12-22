//! Programme lancé pour traiter des données peut-être piégées : mémoire et durée bornées, aucun
//! autre programme lancé, et arrêt garanti en même temps que NEXUS.

use std::ffi::OsStr;
use std::io::{self, Read as _, Write as _};
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};
use std::os::windows::process::CommandExt as _;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_ACTIVE_PROCESS,
    JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOB_OBJECT_LIMIT_PROCESS_MEMORY, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectExtendedLimitInformation, SetInformationJobObject,
};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::core::PCWSTR;

/// Attente entre deux vérifications du programme lancé.
const POLL: Duration = Duration::from_millis(10);

/// Ce que le programme ne peut pas dépasser.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub memory_bytes: usize,
    pub duration: Duration,
    pub output_bytes: u64,
}

/// Fin normale ou plantage du programme.
pub struct Finished {
    /// Code de fin ; un plantage donne un code choisi par Windows.
    pub code: Option<i32>,
    pub output: Vec<u8>,
}

/// Raison pour laquelle le programme n'a rien donné.
#[derive(Debug, thiserror::Error)]
pub enum ConfinedError {
    #[error("programme trop long")]
    TimedOut,
    #[error("programme annulé")]
    Cancelled,
    #[error("réponse trop longue")]
    TooMuchOutput,
    #[error("programme non lancé ou perdu : {:?}, code {:?}", .0.kind(), .0.raw_os_error())]
    System(#[from] io::Error),
}

/// Lance `program` avec `args`, lui donne `input` et attend sa réponse. `is_cancelled` est relu
/// pendant l'attente. Le programme ne reçoit aucune variable d'environnement, sauf `SystemRoot`.
///
/// Les limites s'appliquent avant que le programme reçoive le premier octet de `input`.
///
/// # Errors
///
/// [`ConfinedError`] ; le programme est arrêté dans tous les cas.
pub fn run_confined(
    program: &Path,
    args: &[&OsStr],
    input: Vec<u8>,
    limits: Limits,
    is_cancelled: impl Fn() -> bool,
) -> Result<Finished, ConfinedError> {
    let job = limited_job(limits.memory_bytes)?;
    let mut running = Running(spawn(program, args)?);
    assign(&job, &running.0)?;
    let (writer, reader) = connect(&mut running.0, input, limits.output_bytes)?;
    let status = running.wait_for(limits.duration, &is_cancelled, Child::try_wait)?;
    // Ses deux tuyaux se ferment avec lui, sauf si un programme lancé par NEXUS au même instant en a
    // hérité : l'attente reste donc bornée.
    running.wait_for(limits.duration, is_cancelled, |_child| {
        Ok((writer.is_finished() && reader.is_finished()).then_some(()))
    })?;
    match joined(writer) {
        Ok(()) => {}
        // Il peut finir sans avoir tout lu, s'il refuse les données dès le début.
        Err(error) => tracing::debug!(kind = ?error.kind(), "données pas toutes lues"),
    }
    let output = joined(reader)?;
    if output.len() as u64 > limits.output_bytes {
        return Err(ConfinedError::TooMuchOutput);
    }
    Ok(Finished {
        code: status.code(),
        output,
    })
}

/// Programme lancé, arrêté s'il est abandonné.
struct Running(Child);

impl Running {
    /// Attend que `check` donne un résultat, pendant `duration` au plus.
    fn wait_for<T>(
        &mut self,
        duration: Duration,
        is_cancelled: impl Fn() -> bool,
        check: impl Fn(&mut Child) -> io::Result<Option<T>>,
    ) -> Result<T, ConfinedError> {
        let start = Instant::now();
        loop {
            if let Some(found) = check(&mut self.0)? {
                return Ok(found);
            }
            if is_cancelled() {
                return Err(ConfinedError::Cancelled);
            }
            if start.elapsed() >= duration {
                return Err(ConfinedError::TimedOut);
            }
            thread::sleep(POLL);
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        // Sans effet si le programme est déjà fini.
        if let Err(error) = self.0.kill() {
            tracing::warn!(kind = ?error.kind(), "programme confiné non arrêté");
        }
    }
}

fn spawn(program: &Path, args: &[&OsStr]) -> io::Result<Child> {
    let mut command = Command::new(program);
    command
        .args(args)
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        // Un message d'erreur pourrait citer les données.
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW.0);
    if let Some(root) = std::env::var_os("SystemRoot") {
        command.env("SystemRoot", root);
    }
    command.spawn()
}

type Pipes = (JoinHandle<io::Result<()>>, JoinHandle<io::Result<Vec<u8>>>);

/// Donne `input` et recueille la réponse sur deux fils : l'un ne doit pas bloquer l'autre.
fn connect(child: &mut Child, input: Vec<u8>, output_bytes: u64) -> io::Result<Pipes> {
    let missing = || io::Error::from(io::ErrorKind::BrokenPipe);
    let mut stdin = child.stdin.take().ok_or_else(missing)?;
    let stdout = child.stdout.take().ok_or_else(missing)?;
    let writer = thread::Builder::new().spawn(move || stdin.write_all(&input))?;
    let reader = thread::Builder::new().spawn(move || {
        let mut output = Vec::new();
        stdout.take(output_bytes + 1).read_to_end(&mut output)?;
        Ok(output)
    })?;
    Ok((writer, reader))
}

fn joined<T>(thread: JoinHandle<io::Result<T>>) -> io::Result<T> {
    thread
        .join()
        .map_err(|_panic| io::Error::other("fil interrompu"))?
}

/// Groupe de processus qui tient les limites ; sa fermeture arrête le programme.
fn limited_job(memory_bytes: usize) -> io::Result<OwnedHandle> {
    // SAFETY: aucun pointeur n'est donné : attributs par défaut et groupe sans nom.
    let job = unsafe { CreateJobObjectW(None, PCWSTR::null()) }?;
    // SAFETY: `job` vient d'être créé et n'appartient à personne d'autre.
    let job = unsafe { OwnedHandle::from_raw_handle(job.0) };
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_ACTIVE_PROCESS
        | JOB_OBJECT_LIMIT_PROCESS_MEMORY
        | JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        // Un plantage n'ouvre pas de fenêtre et n'envoie pas de rapport à Microsoft.
        | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
    limits.BasicLimitInformation.ActiveProcessLimit = 1;
    limits.ProcessMemoryLimit = memory_bytes;
    let size = u32::try_from(size_of_val(&limits)).map_err(io::Error::other)?;
    // SAFETY: `limits` a le type attendu pour cette classe, sa taille est exacte et il vit pendant
    // l'appel ; `job` est ouvert.
    unsafe {
        SetInformationJobObject(
            HANDLE(job.as_raw_handle()),
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size,
        )
    }?;
    Ok(job)
}

fn assign(job: &OwnedHandle, child: &Child) -> io::Result<()> {
    // SAFETY: les deux poignées sont ouvertes et appartiennent à l'appelant pendant l'appel.
    unsafe {
        AssignProcessToJobObject(HANDLE(job.as_raw_handle()), HANDLE(child.as_raw_handle()))
    }?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMITS: Limits = Limits {
        memory_bytes: 256 * 1024 * 1024,
        duration: Duration::from_secs(30),
        output_bytes: 1024 * 1024,
    };

    /// Fait attendre `cmd` jusqu'à ses données : avant, les limites ne sont peut-être pas posées.
    const WAIT: &str = "set /p line=& ";

    /// Lance un programme de Windows.
    fn run(
        program: &str,
        args: &[&str],
        input: &[u8],
        limits: Limits,
        is_cancelled: bool,
    ) -> Result<Finished, ConfinedError> {
        let system = std::env::var_os("SystemRoot").expect("dossier de Windows");
        let program = Path::new(&system).join("System32").join(program);
        let args: Vec<&OsStr> = args.iter().map(OsStr::new).collect();
        run_confined(&program, &args, input.to_vec(), limits, || is_cancelled)
    }

    #[test]
    fn should_give_back_output_when_program_ends() {
        // Arrange
        let input = b"b\r\na\r\n".repeat(20_000);

        // Act
        let finished = run("findstr.exe", &["b"], &input, LIMITS, false).expect("programme fini");

        // Assert
        assert_eq!(finished.code, Some(0));
        assert!(finished.output == b"b\r\n".repeat(20_000));
    }

    #[test]
    fn should_give_code_when_program_ends_before_reading_everything() {
        // Arrange
        let input = b"a\r\n".repeat(400_000);
        let command = format!("{WAIT}exit 7");

        // Act
        let finished = run("cmd.exe", &["/C", &command], &input, LIMITS, false);

        // Assert
        assert!(finished.is_ok_and(|finished| finished.code == Some(7)));
    }

    #[test]
    fn should_stop_program_when_it_lasts_too_long() {
        // Arrange
        let limits = Limits {
            duration: Duration::from_millis(200),
            ..LIMITS
        };

        // Act
        let finished = run("ping.exe", &["-n", "60", "127.0.0.1"], b"", limits, false);

        // Assert
        assert!(matches!(finished, Err(ConfinedError::TimedOut)));
    }

    #[test]
    fn should_stop_program_when_cancelled() {
        // Act
        let finished = run("ping.exe", &["-n", "60", "127.0.0.1"], b"", LIMITS, true);

        // Assert
        assert!(matches!(finished, Err(ConfinedError::Cancelled)));
    }

    #[test]
    fn should_refuse_output_when_longer_than_limit() {
        // Arrange
        let limits = Limits {
            output_bytes: 10,
            ..LIMITS
        };

        // Act
        let finished = run("findstr.exe", &["a"], b"aaaaaaaaaaaaaaa\r\n", limits, false);

        // Assert
        assert!(matches!(finished, Err(ConfinedError::TooMuchOutput)));
    }

    #[test]
    fn should_block_program_when_it_launches_another() {
        // Arrange
        let command = format!("{WAIT}where.exe cmd.exe");

        // Act
        let finished = run("cmd.exe", &["/C", &command], b"a\r\n", LIMITS, false);

        // Assert
        assert!(
            finished.is_ok_and(|finished| finished.code != Some(0) && finished.output.is_empty())
        );
    }

    #[test]
    fn should_report_system_error_when_program_is_missing() {
        // Act
        let finished = run("nexus-absent.exe", &[], b"", LIMITS, false);

        // Assert
        assert!(matches!(finished, Err(ConfinedError::System(_))));
    }

    /// Programme lancé par `asks_400_mb`, et non un test : il attend ses données, demande 400 Mo et
    /// dit s'il les a eus.
    #[test]
    #[ignore = "programme lancé par les tests de la limite de mémoire"]
    fn memory_probe() {
        let mut line = String::new();
        io::stdin().read_line(&mut line).expect("données reçues");
        let is_given = Vec::<u8>::new().try_reserve_exact(400 << 20).is_ok();
        writeln!(io::stdout(), "mémoire accordée : {is_given}").expect("réponse écrite");
    }

    /// Réponse de [`memory_probe`], lancé avec `memory_bytes`.
    fn asks_400_mb(memory_bytes: usize) -> String {
        let limits = Limits {
            memory_bytes,
            ..LIMITS
        };
        let program = std::env::current_exe().expect("programme de test");
        let args = ["--exact", "confined::tests::memory_probe", "--ignored"].map(OsStr::new);
        let finished = run_confined(&program, &args, b"a\n".to_vec(), limits, || false);
        String::from_utf8(finished.expect("programme fini").output).expect("texte")
    }

    #[test]
    fn should_deny_memory_when_program_asks_more_than_limit() {
        // Act
        let answer = asks_400_mb(256 << 20);

        // Assert
        assert!(answer.contains("mémoire accordée : false"));
    }

    #[test]
    fn should_give_memory_when_program_stays_under_limit() {
        // Act
        let answer = asks_400_mb(1024 << 20);

        // Assert
        assert!(answer.contains("mémoire accordée : true"));
    }
}
