use clap::PossibleValue;

/// Name dart uses for the architecture this binary was built for.
///
/// Archs without a dart sdk are returned as is, so that they get rejected as an invalid value
/// instead of downloading an sdk that cannot run.
pub fn platform_arch() -> &'static str {
    match std::env::consts::ARCH {
        "x86_64" => "x64",
        "x86" => "ia32",
        "aarch64" => "arm64",
        other => other, // `arm` and `riscv64` have the same name in dart
    }
}

/// All supported archs. These are the ones dart binaries are built for.
pub fn supported_archs() -> [PossibleValue<'static>; 5] {
    [
        PossibleValue::new("arm").alias("armv7"),
        PossibleValue::new("arm64"),
        PossibleValue::new("x64"),
        PossibleValue::new("ia32").alias("x86"),
        PossibleValue::new("riscv64"),
    ]
}

#[derive(Debug, Clone, PartialEq)]
pub enum Arch {
    X64,
    Arm64,
    Arm,
    Ia32,
    Riscv64,
}

impl Arch {
    fn to_str(&self) -> &'static str {
        match self {
            Arch::Arm => "arm",
            Arch::Arm64 => "arm64",
            Arch::X64 => "x64",
            Arch::Ia32 => "ia32",
            Arch::Riscv64 => "riscv64",
        }
    }
}

impl std::str::FromStr for Arch {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "arm" | "armv7" => Ok(Arch::Arm),
            "arm64" => Ok(Arch::Arm64),
            "x64" => Ok(Arch::X64),
            "ia32" | "x86" => Ok(Arch::Ia32),
            "riscv64" => Ok(Arch::Riscv64),
            unknown => Err(anyhow::anyhow!(
                "Unknown arch {unknown}. Must be one of {}",
                supported_archs().map(|v| v.get_name()).join(", ")
            )),
        }
    }
}
impl std::fmt::Display for Arch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.to_str())
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use std::str::FromStr;

    #[test]
    fn test_arch_from_str() {
        assert_eq!(Arch::from_str("x64").unwrap(), Arch::X64);
        assert_eq!(Arch::from_str("armv7").unwrap(), Arch::Arm);
        assert_eq!(Arch::from_str("x86").unwrap(), Arch::Ia32);
    }

    #[test]
    fn test_arch_err() {
        assert!(Arch::from_str("bjbjka").is_err());
    }

    #[test]
    fn test_arch_to_str() {
        assert_eq!(Arch::X64.to_str(), "x64");
    }

    /// Every name offered by the cli has to be accepted by the parser and map back to itself
    #[test]
    fn test_supported_archs_parse() {
        for value in supported_archs() {
            let name = value.get_name();
            assert_eq!(Arch::from_str(name).unwrap().to_str(), name);
        }
    }

    #[test]
    fn test_platform_arch_is_supported() {
        assert_eq!(
            Arch::from_str(platform_arch()).unwrap().to_str(),
            platform_arch()
        );
    }
}
