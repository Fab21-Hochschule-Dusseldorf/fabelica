//! VDI/VDE/NAMUR 2658 (Module Type Package): the attributes of the library's MTP blocks (the one place
//! that knows them), the process equipment assembly (PEA) a diagram of the blocks is, and the MTP that
//! describes it: AML (CAEX 3.0) in an OPC package (`.mtp`), and the same AML alone (`.aml`, what Recipol
//! reads). What reads the table besides: the PLC frame and the virtual PEA's server (their acknowledgements).
use super::*;

/// How an attribute behaves: the model's, read (Read); written by the POL and kept (Held); written as a
/// pulse, back to 0 once a cycle has taken it (Pulse); a procedure chosen, back to 0 as its service starts
/// (AckAtStart). Sheet 4, tables 13 and 16.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum AttrKind {
    #[default]
    Read,
    Held,
    Pulse,
    AckAtStart,
}

/// An attribute: its name (the block's variable of that name), its MTP type, how it behaves; one the POL
/// writes and that needs a start other than 0, the block's parameter that gives it (VAHLim's AHLim).
#[derive(Debug)]
pub struct Attr {
    pub name: &'static str,
    pub ty: &'static str,
    pub kind: AttrKind,
    pub start: Option<&'static str>,
}

/// A block of `Fabelica.Automation.MTP`: its class, its data object's class in the MTP, its attributes;
/// whether it runs once a cycle Ts (the PLC task's). A configuration's (VMin, VMax, VSclMin, VSclMax,
/// VUnit) are written with their values too.
#[derive(Debug)]
pub struct Block {
    pub class: &'static str,
    pub suc: &'static str,
    pub attrs: &'static [Attr],
    pub ts: bool,
}

const fn a(name: &'static str, ty: &'static str, kind: AttrKind) -> Attr {
    Attr { name, ty, kind, start: None }
}
/// A text (STRING) the POL reads, its block's String parameter `param`'s: in the MTP and the PLC's frame
/// alone, no signal of the function block (GALEC knows no strings).
const fn t(name: &'static str, param: &'static str) -> Attr {
    Attr { name, ty: "STRING", kind: Read, start: Some(param) }
}
/// One the POL may write too (the PeaInformationLabel's AssetId …), starting at its parameter's.
const fn tw(name: &'static str, param: &'static str) -> Attr {
    Attr { name, ty: "STRING", kind: Held, start: Some(param) }
}
/// Written by the POL and kept, its start the block's parameter `start` (or that number, `"255"`).
const fn w(name: &'static str, ty: &'static str, start: &'static str) -> Attr {
    Attr { name, ty, kind: Held, start: Some(start) }
}
use AttrKind::*;

/// What every service and service parameter has for its modes (sheet 4, tables 13 and 16): the operator's
/// requests (pulses), the PEA's logic's (with StateChannel, SrcChannel), what is in force, and its quality.
macro_rules! modes {
    (ops) => {
        [a("StateOffOp", "BOOL", Pulse), a("StateOpOp", "BOOL", Pulse), a("StateAutOp", "BOOL", Pulse), a("SrcIntOp", "BOOL", Pulse), a("SrcExtOp", "BOOL", Pulse)]
    };
    (acts) => {
        [a("StateOffAct", "BOOL", Read), a("StateOpAct", "BOOL", Read), a("StateAutAct", "BOOL", Read), a("SrcIntAct", "BOOL", Read), a("SrcExtAct", "BOOL", Read), a("StateChannel", "BOOL", Read), a("SrcChannel", "BOOL", Read),
         a("StateOffAut", "BOOL", Read), a("StateOpAut", "BOOL", Read), a("StateAutAut", "BOOL", Read), a("SrcIntAut", "BOOL", Read), a("SrcExtAut", "BOOL", Read), a("WQC", "BYTE", Read)]
    };
}
macro_rules! cat {
    ($($part:expr),* $(,)?) => {{
        const N: usize = 0 $(+ $part.len())*;
        const ALL: [Attr; N] = {
            let mut out = [const { Attr { name: "", ty: "", kind: Read, start: None } }; N];
            let mut k = 0;
            $(
                let p = $part;
                let mut i = 0;
                while i < p.len() {
                    out[k] = Attr { name: p[i].name, ty: p[i].ty, kind: p[i].kind, start: p[i].start };
                    k += 1;
                    i += 1;
                }
            )*
            out
        };
        &ALL
    }};
}
const SERVICE: &[Attr] = cat!(
    [a("CommandOp", "DWORD", Pulse), a("CommandExt", "DWORD", Pulse), a("ProcedureOp", "DWORD", AckAtStart), a("ProcedureExt", "DWORD", AckAtStart)],
    modes!(ops),
    [a("OSLevel", "BYTE", Held), a("StateCur", "DWORD", Read), a("CommandEn", "DWORD", Read), a("ProcedureCur", "DWORD", Read), a("ProcedureReq", "DWORD", Read), a("CommandInt", "DWORD", Read), a("ProcedureInt", "DWORD", Read)],
    modes!(acts),
    [a("PosTextID", "DWORD", Read), a("InteractQuestionID", "DWORD", Read), a("InteractAnswerID", "DWORD", Pulse), Attr { name: "InteractAddInfo", ty: "STRING", kind: Read, start: None }],
    [a("ProcParamApplyEn", "BOOL", Read), a("ProcParamApplyExt", "BOOL", Pulse), a("ProcParamApplyOp", "BOOL", Pulse), a("ProcParamApplyInt", "BOOL", Read),
     a("ConfigParamApplyEn", "BOOL", Read), a("ConfigParamApplyExt", "BOOL", Pulse), a("ConfigParamApplyOp", "BOOL", Pulse), a("ConfigParamApplyInt", "BOOL", Read), a("ReportValueFreeze", "BOOL", Held)],
);
macro_rules! serv_param {
    ($v:literal, $limits:expr) => {
        cat!(
            [a("VExt", $v, Held), a("VOp", $v, Held), a("ApplyExt", "BOOL", Pulse), a("ApplyOp", "BOOL", Pulse), a("OSLevel", "BYTE", Held), w("Sync", "BOOL", "Synced")],
            modes!(ops),
            [a("VInt", $v, Read), a("VReq", $v, Read), a("VOut", $v, Read), a("VFbk", $v, Read)],
            $limits,
            [a("ApplyEn", "BOOL", Read), a("ApplyInt", "BOOL", Read)],
            modes!(acts),
        )
    };
}
const ANA_LIMITS: [Attr; 5] = [a("VMin", "REAL", Read), a("VMax", "REAL", Read), a("VSclMin", "REAL", Read), a("VSclMax", "REAL", Read), a("VUnit", "INT", Read)];
const DINT_LIMITS: [Attr; 5] = [a("VMin", "DINT", Read), a("VMax", "DINT", Read), a("VSclMin", "DINT", Read), a("VSclMax", "DINT", Read), a("VUnit", "INT", Read)];
const NO_LIMITS: [Attr; 0] = [];
/// A view's (sheet 3, 2020-09, table 24: its value, scale and unit; WQC, table 23). OSLevel the monitors only.
const ANA_VIEW: &[Attr] = &[a("V", "REAL", Read), a("VSclMin", "REAL", Read), a("VSclMax", "REAL", Read), a("VUnit", "INT", Read), a("WQC", "BYTE", Read)];
const OS_LEVEL: [Attr; 1] = [a("OSLevel", "BYTE", Held)];
/// AnaMon's limits (sheet 3, 2020-09, table 25): each enabled by the PEA, set by the POL, active while V is beyond it.
macro_rules! limit {
    ($l:literal) => {
        limit!($l, "REAL")
    };
    ($l:literal, $t:literal) => {
        [a(concat!("V", $l, "En"), "BOOL", Read), w(concat!("V", $l, "Lim"), $t, concat!($l, "Lim")), a(concat!("V", $l, "Act"), "BOOL", Read)]
    };
}
const ANA_MON: &[Attr] = cat!(ANA_VIEW, OS_LEVEL, limit!("AH"), limit!("WH"), limit!("TH"), limit!("TL"), limit!("WL"), limit!("AL"));
/// DIntView (table 26) and DIntMon (table 27): AnaView's and AnaMon's, whole numbers.
const DINT_VIEW: &[Attr] = &[a("V", "DINT", Read), a("VSclMin", "DINT", Read), a("VSclMax", "DINT", Read), a("VUnit", "INT", Read), a("WQC", "BYTE", Read)];
const DINT_MON: &[Attr] = cat!(DINT_VIEW, OS_LEVEL, limit!("AH", "DINT"), limit!("WH", "DINT"), limit!("TH", "DINT"), limit!("TL", "DINT"), limit!("WL", "DINT"), limit!("AL", "DINT"));
/// A binary value's texts (VState0/1: sheet 3, 2020-09, tables 28, 36, 37; sheet 4, tables 19, 25).
const VSTATE: [Attr; 2] = [t("VState0", "State0"), t("VState1", "State1")];
const BIN_VIEW: &[Attr] = cat!([a("V", "BOOL", Read), a("WQC", "BYTE", Read)], VSTATE);
/// BinMon's flutter monitoring (2020-09, table 29).
const BIN_MON: &[Attr] = cat!(BIN_VIEW, OS_LEVEL, [a("VFlutEn", "BOOL", Read), w("VFlutTi", "REAL", "FlutTi"), w("VFlutCnt", "INT", "FlutCnt"), a("VFlutAct", "BOOL", Read)]);
/// An active element's operation mode (sheet 3, 2020-09, table 15: no source mode), as a service's without Src*.
const STATE_MODES: [Attr; 10] = [
    a("StateOffOp", "BOOL", Pulse), a("StateOpOp", "BOOL", Pulse), a("StateAutOp", "BOOL", Pulse), a("StateOffAct", "BOOL", Read), a("StateOpAct", "BOOL", Read), a("StateAutAct", "BOOL", Read),
    a("StateChannel", "BOOL", Read), a("StateOffAut", "BOOL", Read), a("StateOpAut", "BOOL", Read), a("StateAutAut", "BOOL", Read),
];
/// Its locks and reset (tables 17 and 19), and what every active element has (table 38).
const LOCKS: [Attr; 10] = [
    a("PermEn", "BOOL", Read), a("Permit", "BOOL", Read), a("IntlEn", "BOOL", Read), a("Interlock", "BOOL", Read), a("ProtEn", "BOOL", Read), a("Protect", "BOOL", Read),
    a("ResetOp", "BOOL", Pulse), a("ResetAut", "BOOL", Read), a("OSLevel", "BYTE", Held), a("WQC", "BYTE", Read),
];
/// Feedback Monitoring (table 18): MonEn the POL switches, its start the block's Monitor.
const MON: [Attr; 6] = [w("MonEn", "BOOL", "Monitor"), a("MonSafePos", "BOOL", Read), a("MonStatErr", "BOOL", Read), a("MonDynErr", "BOOL", Read), a("MonStatTi", "REAL", Read), a("MonDynTi", "REAL", Read)];
/// BinVlv (table 40).
const BIN_VLV: &[Attr] = cat!(
    STATE_MODES,
    [a("SafePos", "BOOL", Read), a("SafePosEn", "BOOL", Read), a("SafePosAct", "BOOL", Read), a("OpenOp", "BOOL", Pulse), a("CloseOp", "BOOL", Pulse), a("OpenAut", "BOOL", Read), a("CloseAut", "BOOL", Read),
     a("Ctrl", "BOOL", Read), a("OpenFbkCalc", "BOOL", Read), a("OpenFbk", "BOOL", Read), a("CloseFbkCalc", "BOOL", Read), a("CloseFbk", "BOOL", Read)],
    LOCKS,
);
/// BinDrv (table 44).
const BIN_DRV: &[Attr] = cat!(
    STATE_MODES,
    [a("SafePos", "BOOL", Read), a("SafePosAct", "BOOL", Read), a("FwdEn", "BOOL", Read), a("RevEn", "BOOL", Read), a("StopOp", "BOOL", Pulse), a("FwdOp", "BOOL", Pulse), a("RevOp", "BOOL", Pulse),
     a("StopAut", "BOOL", Read), a("FwdAut", "BOOL", Read), a("RevAut", "BOOL", Read), a("FwdCtrl", "BOOL", Read), a("RevCtrl", "BOOL", Read), a("RevFbkCalc", "BOOL", Read), a("RevFbk", "BOOL", Read),
     a("FwdFbkCalc", "BOOL", Read), a("FwdFbk", "BOOL", Read), a("Trip", "BOOL", Read)],
    LOCKS,
);
/// An analog one's source mode (sheet 3, 2020-09, table 16: Internal, Manual).
const SRC_MODES: [Attr; 7] = [
    a("SrcChannel", "BOOL", Read), a("SrcManAut", "BOOL", Read), a("SrcIntAut", "BOOL", Read), a("SrcIntOp", "BOOL", Pulse), a("SrcManOp", "BOOL", Pulse), a("SrcIntAct", "BOOL", Read), a("SrcManAct", "BOOL", Read),
];
/// Its set point (`Pos`, `Rpm`): scale, unit, limits, the PEA's and the POL's, the one read back, the one in force.
macro_rules! setpoint {
    ($x:literal) => {
        [a(concat!($x, "SclMin"), "REAL", Read), a(concat!($x, "SclMax"), "REAL", Read), a(concat!($x, "Unit"), "INT", Read), a(concat!($x, "Min"), "REAL", Read), a(concat!($x, "Max"), "REAL", Read),
         a(concat!($x, "Int"), "REAL", Read), w(concat!($x, "Man"), "REAL", "ManualStart"), a(concat!($x, "Rbk"), "REAL", Read), a($x, "REAL", Read), a(concat!($x, "FbkCalc"), "BOOL", Read), a(concat!($x, "Fbk"), "REAL", Read)]
    };
}
/// AnaVlv (table 42).
const ANA_VLV: &[Attr] = cat!(
    STATE_MODES, SRC_MODES,
    [a("SafePos", "BOOL", Read), a("SafePosEn", "BOOL", Read), a("SafePosAct", "BOOL", Read), a("OpenAut", "BOOL", Read), a("CloseAut", "BOOL", Read), a("OpenOp", "BOOL", Pulse), a("CloseOp", "BOOL", Pulse),
     a("OpenAct", "BOOL", Read), a("CloseAct", "BOOL", Read), a("OpenFbkCalc", "BOOL", Read), a("OpenFbk", "BOOL", Read), a("CloseFbkCalc", "BOOL", Read), a("CloseFbk", "BOOL", Read)],
    setpoint!("Pos"),
    LOCKS,
);
/// AnaDrv (table 46).
const ANA_DRV: &[Attr] = cat!(
    STATE_MODES, SRC_MODES,
    [a("SafePos", "BOOL", Read), a("SafePosAct", "BOOL", Read), a("FwdEn", "BOOL", Read), a("RevEn", "BOOL", Read), a("StopOp", "BOOL", Pulse), a("FwdOp", "BOOL", Pulse), a("RevOp", "BOOL", Pulse),
     a("StopAut", "BOOL", Read), a("FwdAut", "BOOL", Read), a("RevAut", "BOOL", Read), a("FwdCtrl", "BOOL", Read), a("RevCtrl", "BOOL", Read), a("RevFbkCalc", "BOOL", Read), a("RevFbk", "BOOL", Read),
     a("FwdFbkCalc", "BOOL", Read), a("FwdFbk", "BOOL", Read), a("Trip", "BOOL", Read)],
    setpoint!("Rpm"),
    LOCKS,
);
/// PIDCtrl (table 39).
const PID_CTRL: &[Attr] = cat!(
    STATE_MODES, SRC_MODES,
    [a("PV", "REAL", Read), a("PVSclMin", "REAL", Read), a("PVSclMax", "REAL", Read), a("PVUnit", "INT", Read), w("SPMan", "REAL", "SPStart"), a("SPInt", "REAL", Read),
     a("SPSclMin", "REAL", Read), a("SPSclMax", "REAL", Read), a("SPUnit", "INT", Read), a("SPIntMin", "REAL", Read), a("SPIntMax", "REAL", Read), a("SPManMin", "REAL", Read), a("SPManMax", "REAL", Read),
     a("SP", "REAL", Read), w("MVMan", "REAL", "YStart"), a("MV", "REAL", Read), a("MVMin", "REAL", Read), a("MVMax", "REAL", Read), a("MVUnit", "INT", Read), a("MVSclMin", "REAL", Read), a("MVSclMax", "REAL", Read),
     w("P", "REAL", "Kp"), w("Ti", "REAL", "Tn"), w("Td", "REAL", "Tv"), a("OSLevel", "BYTE", Held), a("WQC", "BYTE", Read)],
);
/// A lock view's input (tables 49 to 51, their classes right under DataAssembly as the tables have them; its
/// text, In1Txt …, its block's Text1 …).
macro_rules! lock_in {
    ($i:literal) => {
        [a(concat!("In", $i, "En"), "BOOL", Read), a(concat!("In", $i), "BOOL", Read), a(concat!("In", $i, "QC"), "BYTE", Read), a(concat!("In", $i, "Inv"), "BOOL", Read), t(concat!("In", $i, "Txt"), concat!("Text", $i))]
    };
}
const LOCK_OUT: [Attr; 3] = [a("Out", "BOOL", Read), a("OutQC", "BYTE", Read), a("WQC", "BYTE", Read)];
const LOCK_VIEW4: &[Attr] = cat!([a("Logic", "BOOL", Read)], lock_in!("1"), lock_in!("2"), lock_in!("3"), lock_in!("4"), LOCK_OUT);
const LOCK_VIEW8: &[Attr] = cat!([a("Logic", "BOOL", Read)], lock_in!("1"), lock_in!("2"), lock_in!("3"), lock_in!("4"), lock_in!("5"), lock_in!("6"), lock_in!("7"), lock_in!("8"), LOCK_OUT);
const LOCK_VIEW16: &[Attr] = cat!(
    [a("Logic", "BOOL", Read)],
    lock_in!("1"), lock_in!("2"), lock_in!("3"), lock_in!("4"), lock_in!("5"), lock_in!("6"), lock_in!("7"), lock_in!("8"),
    lock_in!("9"), lock_in!("10"), lock_in!("11"), lock_in!("12"), lock_in!("13"), lock_in!("14"), lock_in!("15"), lock_in!("16"),
    LOCK_OUT,
);
/// An operation element (tables 31, 32, 34): the POL's value VMan, the one in force VOut, the one as given VRbk,
/// the quantity it acts on VFbk; BinMan (table 36) without limits and readback, with its VState0/1 texts.
macro_rules! man {
    ($t:literal) => {
        [a("VOut", $t, Read), a("VSclMin", $t, Read), a("VSclMax", $t, Read), a("VUnit", "INT", Read), w("VMan", $t, "ManualStart"), a("VMin", $t, Read), a("VMax", $t, Read),
         a("VRbk", $t, Read), a("VFbk", $t, Read), a("OSLevel", "BYTE", Held)]
    };
}
const BIN_MAN: &[Attr] = cat!([a("VOut", "BOOL", Read), w("VMan", "BOOL", "ManualStart"), a("VFbk", "BOOL", Read), a("OSLevel", "BYTE", Held)], VSTATE);
/// What the ...Int ones add (tables 33, 35, 37): the PEA's logic's value VInt, the source mode, their quality.
macro_rules! man_int {
    ($t:literal) => {
        [a("VInt", $t, Read), a("WQC", "BYTE", Read)]
    };
}
/// A process value the POL gives (InputElement, sheet 4, tables 22 to 25): its value and quality; an
/// analog or integer one's unit and scale, configured by the POL and applied. (VQC and UnitExt start as
/// the block has them, 255 and its Unit's code: an Apply of a scale alone keeps the unit)
macro_rules! pv_in {
    ($t:literal) => {
        [a("WQC", "BYTE", Read), w("VQC", "BYTE", "255"), a("OSLevel", "BYTE", Held), w("V", $t, "Start"), a("UnitCur", "INT", Read), a("SclMinCur", $t, Read), a("SclMaxCur", $t, Read),
         w("UnitExt", "INT", "Unit"), w("SclMinExt", $t, "SclMin"), w("SclMaxExt", $t, "SclMax"), a("Apply", "BOOL", Pulse), a("ApplyEn", "BOOL", Read)]
    };
}
/// The PEA's identity (sheet 1, 2022-01, table 31): the operator's three texts the POL may set, the
/// maker's the PEA gives; its health and its parameters' revision.
const PEA_INFO: &[Attr] = &[
    tw("AssetId", "AssetId"), tw("ComponentName", "ComponentName"), tw("DeviceClass", "DeviceClass"), a("DeviceHealth", "BYTE", Read), t("DeviceManual", "DeviceManual"),
    t("DeviceRevision", "DeviceRevision"), t("HardwareRevision", "HardwareRevision"), t("Manufacturer", "Manufacturer"), t("ManufacturerUri", "ManufacturerUri"), t("Model", "Model"),
    t("ProductCode", "ProductCode"), t("ProductInstanceUri", "ProductInstanceUri"), a("RevisionCounter", "INT", Read), t("SerialNumber", "SerialNumber"), t("SoftwareRevision", "SoftwareRevision"),
];
const DA: &str = "MTPDataObjectSUCLib/DataAssembly/";

/// The blocks, as the library has them (`scripts/library.py`, its MTP part).
pub const BLOCKS: &[Block] = &[
    Block { class: "Service", suc: "ServiceElement/ServiceControl", attrs: SERVICE, ts: true },
    Block { class: "Procedure", suc: "ServiceElement/ProcedureHealthView", attrs: &[a("CommandInfo", "DWORD", Read), a("WQC", "BYTE", Read)], ts: true },
    Block { class: "AnaServParam", suc: "ServiceElement/ParameterElement/AnaServParam", attrs: serv_param!("REAL", ANA_LIMITS), ts: true },
    Block { class: "DIntServParam", suc: "ServiceElement/ParameterElement/DIntServParam", attrs: serv_param!("DINT", DINT_LIMITS), ts: true },
    Block { class: "BinServParam", suc: "ServiceElement/ParameterElement/BinServParam", attrs: cat!(serv_param!("BOOL", NO_LIMITS), VSTATE), ts: true },
    Block { class: "AnaView", suc: "IndicatorElement/AnaView", attrs: ANA_VIEW, ts: false },
    Block { class: "DIntView", suc: "IndicatorElement/DIntView", attrs: DINT_VIEW, ts: false },
    Block { class: "BinView", suc: "IndicatorElement/BinView", attrs: BIN_VIEW, ts: false },
    Block { class: "AnaMon", suc: "IndicatorElement/AnaView/AnaMon", attrs: ANA_MON, ts: false },
    Block { class: "DIntMon", suc: "IndicatorElement/DIntView/DIntMon", attrs: DINT_MON, ts: false },
    Block { class: "BinMon", suc: "IndicatorElement/BinView/BinMon", attrs: BIN_MON, ts: true },
    Block { class: "BinVlv", suc: "ActiveElement/BinVlv", attrs: BIN_VLV, ts: true },
    Block { class: "MonBinVlv", suc: "ActiveElement/BinVlv/MonBinVlv", attrs: cat!(BIN_VLV, MON), ts: true },
    Block { class: "BinDrv", suc: "ActiveElement/BinDrv", attrs: BIN_DRV, ts: true },
    Block { class: "MonBinDrv", suc: "ActiveElement/BinDrv/MonBinDrv", attrs: cat!(BIN_DRV, MON), ts: true },
    Block { class: "AnaVlv", suc: "ActiveElement/AnaVlv", attrs: ANA_VLV, ts: true },
    Block { class: "MonAnaVlv", suc: "ActiveElement/AnaVlv/MonAnaVlv", attrs: cat!(ANA_VLV, MON, [a("PosReachedFbk", "BOOL", Read), a("PosTolerance", "REAL", Read), a("MonPosTi", "REAL", Read), a("MonPosErr", "BOOL", Read)]), ts: true },
    Block { class: "AnaDrv", suc: "ActiveElement/AnaDrv", attrs: ANA_DRV, ts: true },
    Block {
        class: "MonAnaDrv",
        suc: "ActiveElement/AnaDrv/MonAnaDrv",
        attrs: cat!(ANA_DRV, MON, [a("RpmErr", "REAL", Read), a("RpmAHEn", "BOOL", Read), a("RpmALEn", "BOOL", Read), a("RpmAHAct", "BOOL", Read), a("RpmALAct", "BOOL", Read), w("RpmAHLim", "REAL", "HighLimit"), w("RpmALLim", "REAL", "LowLimit")]),
        ts: true,
    },
    Block { class: "PIDCtrl", suc: "ActiveElement/PIDCtrl", attrs: PID_CTRL, ts: true },
    Block { class: "LockView4", suc: "LockView4", attrs: LOCK_VIEW4, ts: false },
    Block { class: "LockView8", suc: "LockView8", attrs: LOCK_VIEW8, ts: false },
    Block { class: "LockView16", suc: "LockView16", attrs: LOCK_VIEW16, ts: false },
    Block { class: "AnaMan", suc: "OperationElement/AnaMan", attrs: cat!(man!("REAL")), ts: true },
    Block { class: "AnaManInt", suc: "OperationElement/AnaMan/AnaManInt", attrs: cat!(man!("REAL"), man_int!("REAL"), SRC_MODES), ts: true },
    Block { class: "DIntMan", suc: "OperationElement/DIntMan", attrs: cat!(man!("DINT")), ts: true },
    Block { class: "DIntManInt", suc: "OperationElement/DIntMan/DIntManInt", attrs: cat!(man!("DINT"), man_int!("DINT"), SRC_MODES), ts: true },
    Block { class: "BinMan", suc: "OperationElement/BinMan", attrs: BIN_MAN, ts: true },
    Block { class: "BinManInt", suc: "OperationElement/BinMan/BinManInt", attrs: cat!(BIN_MAN, man_int!("BOOL"), SRC_MODES), ts: true },
    Block { class: "AnaProcessValueOut", suc: "IndicatorElement/AnaView", attrs: ANA_VIEW, ts: false },
    Block { class: "AnaReportValue", suc: "IndicatorElement/AnaView", attrs: ANA_VIEW, ts: false },
    Block { class: "AnaProcessValueIn", suc: "InputElement/AnaProcessValueIn", attrs: &pv_in!("REAL"), ts: true },
    Block { class: "DIntProcessValueIn", suc: "InputElement/DIntProcessValueIn", attrs: &pv_in!("DINT"), ts: true },
    Block { class: "BinProcessValueIn", suc: "InputElement/BinProcessValueIn", attrs: cat!([a("WQC", "BYTE", Read), w("VQC", "BYTE", "255"), w("V", "BOOL", "Start")], VSTATE), ts: false },
    Block { class: "PeaInformationLabel", suc: "PeaElement/PeaInformationLabel", attrs: PEA_INFO, ts: false },
];
/// The attributes whose values the MTP carries as well: a parameter's limits and unit, a view's scale.
/// (each with the block's parameter that gives it: an active element's set point's too, PosMin …, RpmMin
/// …, and a PIDCtrl's)
const STATIC: [(&str, &str); 33] = [
    ("VMin", "Min"), ("VMax", "Max"), ("VSclMin", "SclMin"), ("VSclMax", "SclMax"), ("VUnit", "Unit"),
    ("PosMin", "Min"), ("PosMax", "Max"), ("PosSclMin", "SclMin"), ("PosSclMax", "SclMax"), ("PosUnit", "Unit"),
    ("RpmMin", "Min"), ("RpmMax", "Max"), ("RpmSclMin", "SclMin"), ("RpmSclMax", "SclMax"), ("RpmUnit", "Unit"),
    ("PVSclMin", "ScaleMin"), ("PVSclMax", "ScaleMax"), ("PVUnit", "Unit"), ("SPSclMin", "ScaleMin"), ("SPSclMax", "ScaleMax"), ("SPUnit", "Unit"),
    ("SPIntMin", "SPMin"), ("SPIntMax", "SPMax"), ("SPManMin", "SPMin"), ("SPManMax", "SPMax"),
    ("MVMin", "YMin"), ("MVMax", "YMax"), ("MVSclMin", "YMin"), ("MVSclMax", "YMax"), ("MVUnit", "YUnit"),
    ("UnitCur", "Unit"), ("SclMinCur", "SclMin"), ("SclMaxCur", "SclMax"),
];
/// VUnit's codes, by the library's Types.Unit (sheet 3 (2019); kg/s Recipol's, no unit 0): its test holds
/// them against the library's own `unitCode`.
pub const UNITS: [(&str, i32); 13] = [("percent", 1342), ("bar", 1137), ("degC", 1001), ("K", 1000), ("m3h", 1349), ("kgs", 1322), ("m", 1010), ("mm", 1013), ("l", 1038), ("kW", 1190), ("s", 1054), ("minute", 1058), ("none", 0)];
const PKG: &str = "Fabelica.Automation.MTP.";

/// A unit's MTP code, by its name (`Types.Unit.percent`: 1342); one not in UNITS none, 0.
fn unit_code(u: &str) -> String {
    UNITS.iter().find(|(n, _)| u.rsplit('.').next() == Some(*n)).map_or(0, |(_, c)| *c).to_string()
}

/// A block placed in the diagram: its instance name, its block, its configuration's values as given or
/// as its class sets them (a number; none where it is not one).
#[derive(Debug)]
pub struct Inst {
    pub name: String,
    pub block: &'static Block,
    pub statics: Vec<(&'static str, String)>,
    /// (its description in the diagram: its TagDescription, as its name is its TagName)
    pub desc: String,
    /// (its texts, by their parameters: a service's PositionTexts and Questions)
    pub texts: Vec<(&'static str, Vec<String>)>,
}

/// The text parameters the MTP takes from its blocks (sheet 4, 9.3: a service's position texts and
/// its questions with their answers).
const TEXTS: [&str; 2] = ["PositionTexts", "Questions"];

/// A text attribute's value: its block's String parameter's; a PEA's Model, none given, the PEA's name.
fn text_of(pars: &Params, a: &Attr, pea: &str) -> String {
    let v = a.start.map_or(String::new(), |p| pars.text(p));
    if v.is_empty() && a.name == "Model" { pea.to_string() } else { v }
}

/// A Modelica string's text: its quotes off, its escapes read.
fn unquote(s: &str) -> String {
    let s = s.strip_prefix('"').and_then(|s| s.strip_suffix('"')).unwrap_or(s);
    // (each escape read once, left to right: `\n` a line break, `\'` a quote, `\\` a backslash)
    let mut cs = s.chars();
    let mut out = String::new();
    while let Some(c) = cs.next() {
        out.push(if c != '\\' {
            c
        } else {
            match cs.next() {
                Some('n') => '\n',
                Some('t') => '\t',
                Some('r') => '\r',
                Some(e) => e,
                None => c,
            }
        });
    }
    out
}

/// A declaration's own description: its string outside brackets before `annotation` (`V101(…) "Feed
/// valve" annotation(…)`; not a modifier's text, `(State0 = "shut")`).
fn description(decl: &str) -> String {
    let t = lex(decl);
    let (mut depth, mut found) = (0i32, None);
    for k in &t {
        match &decl[k.s..k.e] {
            "annotation" if depth == 0 => break,
            "(" | "{" | "[" => depth += 1,
            ")" | "}" | "]" => depth -= 1,
            _ if depth == 0 && k.k == Kind::Str => found = Some(&decl[k.s..k.e]),
            _ => {}
        }
    }
    found.map_or(String::new(), unquote)
}
/// A procedure of a service: its ProcedureID (its port, Procedures[i]), self-completing or not, its
/// procedure parameters, process values and report values (instance names).
#[derive(Debug)]
pub struct Proc {
    pub name: String,
    pub id: usize,
    pub self_completing: bool,
    pub params: Vec<String>,
    pub values: Vec<String>,
    pub reports: Vec<String>,
    /// (its process values in: ProcessValueIn)
    pub inputs: Vec<String>,
}
/// A service, its procedures by ProcedureID and its configuration parameters.
#[derive(Debug)]
pub struct Svc {
    pub name: String,
    pub procedures: Vec<Proc>,
    pub config: Vec<String>,
    /// (its position texts, PosTextID 1, 2 …; its questions, each with its answers, InteractQuestionID
    /// 1, 2 …, InteractAnswerID 1, 2 …)
    pub positions: Vec<String>,
    pub questions: Vec<(String, Vec<String>)>,
}
/// The PEA a diagram is: its name (the model's), its blocks in the diagram's order, its services, its
/// operator picture (none: no process part in the diagram).
#[derive(Debug)]
pub struct Pea {
    pub name: String,
    pub blocks: Vec<Inst>,
    pub services: Vec<Svc>,
    pub picture: Option<super::hmi::Picture>,
}

/// The PEA of a diagram's MTP blocks, from their instances and connections: a procedure is its service's
/// Procedures[i], i its ProcedureID; a parameter or a value its procedure's whose Parameters its Owner is
/// connected to, a configuration parameter its service's Configuration's. What does not make one is said:
/// a procedure of no service, two on one ProcedureID, a service without a procedure, an Owner open.
pub fn pea_of(text: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> Result<Pea, String> {
    pea(text, dir, libs, true)
}

/// As [pea_of], without its operator picture (none): what needs its services alone, a recipe's BatchML,
/// is not stopped by a part whose symbol's data assembly is unclear.
pub fn services_of(text: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> Result<Pea, String> {
    pea(text, dir, libs, false)
}

fn pea(text: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], with_picture: bool) -> Result<Pea, String> {
    let items = load(text);
    let lib = MoLib::for_dir(dir, libs);
    let scope = scope_of(text);
    let name = model_name(text).ok_or("no model in the text")?;
    let mut blocks = vec![];
    for it in &items {
        let Item::Sym { sym, attrs, extra, .. } = it else { continue };
        let Some(q) = lib.resolve(&scope, sym) else { continue };
        let Some(block) = q.strip_prefix(PKG).and_then(|c| BLOCKS.iter().find(|b| b.class == c)) else { continue };
        let inst = attrs.get("InstName").cloned().unwrap_or_default();
        let desc = extra.first().map_or(String::new(), |d| description(d));
        let mods = attrs.get("Modifiers").cloned().unwrap_or_default();
        let pars = Params::of(&lib, &scope, sym, &mods);
        let value = |n: &str| pars.value(n);
        let statics = STATIC.iter().filter(|(s, _)| block.attrs.iter().any(|a| a.name == *s)).filter_map(|(s, par)| {
            let v = if par.ends_with("Unit") { value(par).and_then(|u| UNITS.iter().find(|(n, _)| u.rsplit('.').next() == Some(*n)).map(|(_, c)| c.to_string())) } else { value(par).map(|v| num_text(&v)) };
            v.map(|v| (*s, v))
        }).chain(block.attrs.iter().filter(|a| a.ty == "STRING").map(|a| (a.name, text_of(&pars, a, &name)))).collect();
        let texts = TEXTS.iter().map(|n| (*n, pars.texts(n))).filter(|(_, t)| !t.is_empty()).collect();
        blocks.push(Inst { name: inst, block, statics, desc, texts });
    }
    // (the PEA's identity once: its manifest and its MTP take one)
    if let Some(second) = blocks.iter().filter(|b| b.block.class == "PeaInformationLabel").nth(1) {
        return Err(format!("{}: a second PeaInformationLabel: a PEA has one identity", second.name));
    }
    // (a block's id is its name's, as the MTP's own elements' are theirs: one named as one of them would share its id)
    if let Some(b) = blocks.iter().find(|b| ["IH", "CommunicationSet", "InstanceList", "SourceList", "OPCServer", "ServiceSet", "Services"].contains(&b.name.as_str())) {
        return Err(format!("{}: a name the MTP's own structure has (its id would be one of two): rename the block", b.name));
    }
    let class_of = |n: &str| blocks.iter().find(|b| b.name == n).map(|b| b.block.class);
    // (the connections' sets: a port and all that is connected to it, Fill.Parameters with each Owner)
    let mut sets: Vec<Vec<String>> = vec![];
    for it in &items {
        let Item::Conn { a, b, .. } = it else { continue };
        let ia = sets.iter().position(|s| s.contains(a));
        let ib = sets.iter().position(|s| s.contains(b));
        match (ia, ib) {
            (Some(i), Some(j)) if i != j => {
                let other = sets.remove(j.max(i));
                sets[j.min(i)].extend(other);
            }
            (Some(_), Some(_)) => {}
            (Some(i), None) => sets[i].push(b.clone()),
            (None, Some(j)) => sets[j].push(a.clone()),
            (None, None) => sets.push(vec![a.clone(), b.clone()]),
        }
    }
    let port = |end: &str| -> Option<(String, String, Option<usize>)> {
        let (inst, rest) = end.split_once('.')?;
        let (p, i) = match rest.split_once('[') {
            Some((p, i)) => (p, i.trim_end_matches(']').trim().parse::<usize>().ok()),
            None => (rest, None),
        };
        Some((inst.to_string(), p.to_string(), i))
    };
    let text = |b: &Inst, n: &str| b.texts.iter().find(|(k, _)| *k == n).map(|(_, t)| t.clone()).unwrap_or_default();
    // (a question with its answers: `Vessel clean?|Yes|No`; an empty one between kept, the answers'
    // numbers, InteractAnswerID, as written)
    let asked = |q: &String| {
        let mut parts = q.split('|').map(|x| x.trim().to_string());
        let question = parts.next().unwrap_or_default();
        let mut answers: Vec<String> = parts.collect();
        while answers.last().is_some_and(|a| a.is_empty()) {
            answers.pop();
        }
        (question, answers)
    };
    let mut services: Vec<Svc> = blocks.iter().filter(|b| b.block.class == "Service")
        .map(|b| Svc { name: b.name.clone(), procedures: vec![], config: vec![], positions: text(b, "PositionTexts"), questions: text(b, "Questions").iter().map(asked).collect() }).collect();
    let mut placed: Vec<String> = vec![];
    let ends = |set: &Vec<String>, cls: &str, p: &str| -> Vec<(String, Option<usize>)> {
        set.iter().filter_map(|e| port(e)).filter(|(i, q, _)| q == p && class_of(i) == Some(cls)).map(|(i, _, k)| (i, k)).collect()
    };
    for set in &sets {
        let procs = ends(set, "Procedure", "Service");
        for (svc, id) in ends(set, "Service", "Procedures") {
            let id = id.ok_or_else(|| format!("{svc}.Procedures: connect each procedure to its own element, Procedures[i], i its ProcedureID"))?;
            // (Modelica's arrays from 1: a ProcedureID 0 would be no procedure the service can run)
            if id == 0 {
                return Err(format!("{svc}.Procedures[0]: its elements are Procedures[1] and on, each a ProcedureID"));
            }
            let s = services.iter_mut().find(|s| s.name == svc).unwrap();
            for (p, _) in &procs {
                if s.procedures.iter().any(|q| q.id == id) {
                    return Err(format!("{svc}.Procedures[{id}]: two procedures on one ProcedureID"));
                }
                let (sym, mods) = items.iter().find_map(|it| match it {
                    Item::Sym { sym, attrs, .. } if attrs.get("InstName").is_some_and(|n| n == p) => Some((sym.clone(), attrs.get("Modifiers").cloned().unwrap_or_default())),
                    _ => None,
                }).unwrap_or_default();
                // (as given, else its class's: the MTP says it, IsSelfCompleting, so it must be known)
                let self_completing = match Params::of(&lib, &scope, &sym, &mods).value("SelfCompleting").as_deref() {
                    Some("true") => true,
                    Some("false") => false,
                    v => return Err(format!("{p}.SelfCompleting: true or false, please{}: the MTP says it", v.map_or(String::new(), |v| format!(", not `{v}`")))),
                };
                s.procedures.push(Proc { name: p.clone(), id, self_completing, params: vec![], values: vec![], reports: vec![], inputs: vec![] });
                placed.push(p.clone());
            }
        }
    }
    for b in blocks.iter().filter(|b| b.block.class == "Procedure") {
        if !placed.contains(&b.name) {
            return Err(format!("{}: a procedure of no service: connect its Service to a service's Procedures[i]", b.name));
        }
    }
    let mut owned: Vec<String> = vec![];
    for set in &sets {
        let owners: Vec<String> = set.iter().filter_map(|e| port(e)).filter(|(i, q, _)| q == "Owner" && class_of(i).is_some()).map(|(i, ..)| i).collect();
        if owners.is_empty() {
            continue;
        }
        let procs = ends(set, "Procedure", "Parameters");
        let configs = ends(set, "Service", "Configuration");
        if procs.len() + configs.len() != 1 {
            return Err(format!("{}: an Owner is connected to one procedure's Parameters or one service's Configuration", owners.join(", ")));
        }
        for o in owners {
            let cls = class_of(&o).unwrap();
            if let Some((p, _)) = procs.first() {
                let proc = services.iter_mut().flat_map(|s| s.procedures.iter_mut()).find(|q| q.name == *p).unwrap();
                match cls {
                    "AnaProcessValueOut" => proc.values.push(o.clone()),
                    "AnaReportValue" => proc.reports.push(o.clone()),
                    c if c.ends_with("ProcessValueIn") => proc.inputs.push(o.clone()),
                    _ => proc.params.push(o.clone()),
                }
            } else if let Some((s, _)) = configs.first() {
                if !cls.ends_with("ServParam") {
                    return Err(format!("{o}: a {cls} is a procedure's value: connect its Owner to a procedure's Parameters"));
                }
                services.iter_mut().find(|v| v.name == *s).unwrap().config.push(o.clone());
            }
            owned.push(o);
        }
    }
    for b in &blocks {
        if b.block.class.ends_with("ServParam") || b.block.class.ends_with("ProcessValueIn") || b.block.class == "AnaProcessValueOut" || b.block.class == "AnaReportValue" {
            if !owned.contains(&b.name) {
                // (a service's Configuration takes service parameters alone)
                let or_config = if b.block.class.ends_with("ServParam") { " or a service's Configuration" } else { "" };
                return Err(format!("{}: its Owner is open: connect it to a procedure's Parameters{or_config}", b.name));
            }
        }
    }
    // (each list in the diagram's order of its blocks)
    let at = |n: &String| blocks.iter().position(|b| b.name == *n);
    for s in services.iter_mut() {
        if s.procedures.is_empty() {
            return Err(format!("{}: a service without a procedure", s.name));
        }
        s.procedures.sort_by_key(|p| p.id);
        s.config.sort_by_key(at);
        for p in s.procedures.iter_mut() {
            for l in [&mut p.params, &mut p.values, &mut p.reports, &mut p.inputs] {
                l.sort_by_key(at);
            }
        }
    }
    let mtp: Vec<(&str, &str)> = blocks.iter().map(|b| (b.name.as_str(), b.block.class)).collect();
    let picture = if with_picture { super::hmi::picture(&items, &lib, &scope, &mtp)? } else { None };
    Ok(Pea { name, blocks, services, picture })
}

/// A block instance's parameters: as its modifiers give them, else as its class does.
struct Params {
    given: Vec<(String, String)>,
    defaults: Vec<(String, String)>,
}
impl Params {
    fn of(lib: &MoLib, scope: &str, sym: &str, mods: &str) -> Params {
        let given = top_level(mods).into_iter().filter_map(|(a, b)| match mod_parts(mods[a..b].trim()) {
            (n, _, Some(v)) => Some((n.to_string(), v.trim().to_string())),
            _ => None,
        }).collect();
        let defaults = lib.symbol_in(scope, sym).map(|d| d.params.iter().map(|p| (p.0.clone(), p.1.clone())).collect()).unwrap_or_default();
        Params { given, defaults }
    }
    /// A String parameter's text, as given or as its class has it; "" for none or an expression (`"a" + "b"`
    /// too: one literal alone).
    fn text(&self, n: &str) -> String {
        self.given.iter().chain(&self.defaults).find(|(k, _)| *k == n).map(|(_, v)| v.trim()).filter(|v| matches!(lex(v).as_slice(), [t] if t.k == Kind::Str)).map_or(String::new(), unquote)
    }
    /// A text parameter's strings, as given or as its class has them (`{"Filling", "Draining"}`), none
    /// empty at the end (`fill("", 0)`: no texts); one empty between kept, the numbers after it theirs
    /// (PosTextID 3 the third).
    fn texts(&self, n: &str) -> Vec<String> {
        let Some(v) = self.given.iter().chain(&self.defaults).find(|(k, _)| *k == n).map(|(_, v)| v.clone()) else { return vec![] };
        let mut out: Vec<String> = lex(&v).iter().filter(|t| t.k == Kind::Str).map(|t| unquote(&v[t.s..t.e])).collect();
        while out.last().is_some_and(|s| s.is_empty()) {
            out.pop();
        }
        out
    }
    /// A parameter's value, a number, a Boolean or a unit (one that names another of its parameters
    /// followed); None for an expression. A number for its name is that number (a start no parameter
    /// gives, VQC's 255).
    fn value(&self, n: &str) -> Option<String> {
        if n.parse::<f64>().is_ok() {
            return Some(n.to_string());
        }
        let mut n = n.to_string();
        for _ in 0..4 {
            let v = self.given.iter().chain(&self.defaults).find(|(k, _)| *k == n)?.1.clone();
            if v.parse::<f64>().is_ok() || v == "true" || v == "false" || v.contains("Types.Unit.") {
                return Some(v);
            }
            n = v;
        }
        None
    }
}

/// An attribute lifted to the diagram's top level for its code export: its block's instance, the
/// block, the attribute; `<instance>_<attribute>` the function block's input or output. The starts of
/// the attributes the POL writes that have one (VAHLim's, its block's AHLim).
#[derive(Debug)]
pub struct Lifted {
    pub inst: String,
    pub block: &'static Block,
    pub starts: Vec<(&'static str, String)>,
}
impl Lifted {
    pub fn signal(&self, a: &Attr) -> String {
        format!("{}_{}", self.inst, a.name)
    }
}

/// Modelica's type of an MTP type: its signal connector's kind.
pub fn mo_kind(ty: &str) -> &'static str {
    match ty {
        "REAL" => "Real",
        "BOOL" => "Boolean",
        _ => "Integer",
    }
}

/// A diagram's MTP blocks' attributes lifted to its top level, for its code export (a PLC runs the
/// PEA): what the POL writes an input `<instance>_<attribute>` given to the block in place of what
/// the diagram gives it (a recipe scripted there), what it reads an output bound to the block's. The
/// text so, and what was lifted; a diagram without MTP blocks as it is (none lifted).
pub fn lifted(text: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> Result<(String, Vec<Lifted>), String> {
    // (its blocks as the library resolves them, as the canvas does: by their names, no imports)
    let mut items = load(text);
    let lib = MoLib::for_dir(dir, libs);
    let scope = scope_of(text);
    let (mut lifted, mut decls, mut placed) = (vec![], String::new(), 0);
    // (a connector of that name there already, a diagram lifted by hand: that one, not a second)
    let there: Vec<(String, String, String)> = items.iter().filter_map(|it| match it {
        Item::Sym { sym, attrs, extra, .. } => Some((attrs.get("InstName")?.clone(), sym.clone(), extra.concat())),
        _ => None,
    }).collect();
    // (a start of its own, `Level_VAHLim(start = 1.9)`, of a connector there)
    let own_start = |n: &str| items.iter().find_map(|it| match it {
        Item::Sym { attrs, .. } if attrs.get("InstName").is_some_and(|i| i == n) => {
            let m = attrs.get("Modifiers")?;
            top_level(m).into_iter().find_map(|(a, b)| match mod_parts(m[a..b].trim()) {
                ("start", _, Some(v)) => Some(v.trim().to_string()),
                _ => None,
            })
        }
        _ => None,
    });
    let own: Vec<(String, Option<String>)> = there.iter().map(|(n, ..)| (n.clone(), own_start(n))).collect();
    // (the connectors there that take their block's start, having none of their own)
    let mut give: Vec<(String, String)> = vec![];
    // (the diagram's connections, which a connector there may be one of)
    let conns: Vec<(String, String)> = items.iter().filter_map(|it| match it { Item::Conn { a, b, .. } => Some((a.clone(), b.clone())), _ => None }).collect();
    for it in items.iter_mut() {
        let Item::Sym { sym, attrs, .. } = it else { continue };
        let Some(block) = lib.resolve(&scope, sym).and_then(|q| q.strip_prefix(PKG).and_then(|c| BLOCKS.iter().find(|b| b.class == c))) else { continue };
        let inst = attrs.get("InstName").cloned().unwrap_or_default();
        let given = attrs.get("Modifiers").cloned().unwrap_or_default();
        let pars = Params::of(&lib, &scope, sym, &given);
        let mut l = Lifted { inst: inst.clone(), block, starts: vec![] };
        let written: Vec<&Attr> = block.attrs.iter().filter(|a| a.kind != Read && a.ty != "STRING").collect();
        // (what the POL writes given by an equation of the diagram: two definitions once lifted; said)
        for a in &written {
            let given = format!("{inst}.{}", a.name);
            if text.lines().any(|l| l.trim_start().strip_prefix(&given).is_some_and(|r| r.trim_start().starts_with('=') && !r.trim_start().starts_with("=="))) {
                return Err(format!("{given} is given by an equation of the diagram, and the POL writes it: take the equation out (a value of the block's own, `{}(…, {} = …)`, gives way to the POL's)", inst, a.name));
            }
        }
        // (its own modifiers kept but those of what is lifted)
        let mut mods: Vec<String> = top_level(&given).into_iter().map(|(a, b)| given[a..b].trim().to_string()).filter(|m| !written.iter().any(|a| mod_parts(m).0 == a.name)).collect();
        // (its texts: no signals, GALEC knowing no strings; the frame's structure starts with them)
        let pea = model_name(text).unwrap_or_default();
        // (an empty one none: a STRING starts empty)
        for a in block.attrs.iter().filter(|a| a.ty == "STRING") {
            let v = text_of(&pars, a, &pea);
            if !v.is_empty() {
                l.starts.push((a.name, v));
            }
        }
        for a in block.attrs.iter().filter(|a| a.ty != "STRING") {
            let (n, k) = (l.signal(a), mo_kind(a.ty));
            // (placed beside the diagram, a column of them: a connector the run takes as one of its signals)
            let at = format!("annotation(Placement(transformation(origin = {{300, {}}}, extent = {{{{-2, -2}}, {{2, 2}}}})))", -4 * placed);
            placed += 1;
            // (what the POL writes and may start at its block's parameter: until the POL writes it, as the
            // block would have it; a connector of the diagram's own too)
            // (a connector there: its own start if it has one, else it is given the block's)
            let start = match a.start.filter(|_| a.kind != Read) {
                Some(p) => {
                    let mine = own.iter().find(|(o, _)| *o == n);
                    let v = match mine.and_then(|(_, s)| s.clone()) {
                        Some(v) if v.parse::<f64>().is_ok() || v == "true" || v == "false" => v,
                        Some(v) => return Err(format!("{n}: its start `{v}`, a number, please: it is the start of {inst}.{} on the PLC too", a.name)),
                        // (a unit its MTP code, UnitExt's)
                        None => pars.value(p).map(|v| if v.contains("Types.Unit.") { unit_code(&v) } else { v }).ok_or_else(|| format!("{inst}.{p}: a number, please: it is the start of {inst}.{}, which the POL may change", a.name))?,
                    };
                    if mine.is_some_and(|(_, s)| s.is_none()) {
                        give.push((n.clone(), v.clone()));
                    }
                    l.starts.push((a.name, v.clone()));
                    format!("(start = {v})")
                }
                None => String::new(),
            };
            // (one there is taken only as the connector it would be: an input of its kind, an output bound or
            // connected to the attribute; another of that name is said)
            if let Some((_, ty, decl)) = there.iter().find(|(name, ..)| *name == n) {
                let side = if a.kind == Read { "Output" } else { "Input" };
                // (an output bound to the attribute itself, `= Filling.StateCur`, not to what is made of it)
                let bound = |d: &str| { let (c, b) = (d.replace(' ', ""), format!("={inst}.{}", a.name)); c.find(&b).is_some_and(|i| { let r = &c[i + b.len()..]; r.starts_with('"') || r.starts_with(';') || r.starts_with("annotation") }) };
                // (or connected to it, the connector Create subsystem made for it: `connect(V101.Pos, V101_Pos)`)
                let attr = format!("{inst}.{}", a.name);
                let connected = conns.iter().any(|(x, y)| (*x == n && *y == attr) || (*y == n && *x == attr));
                let fits = ty.rsplit('.').next() == Some(&format!("{k}{side}")) && (a.kind != Read || bound(decl) || connected);
                if !fits {
                    return Err(format!("{n}: a part of that name is there, and {inst}.{}'s {} is lifted to it: rename it (or make it a {k}{side}{})", a.name, if a.kind == Read { "value" } else { "request" }, if a.kind == Read { format!(" = {inst}.{}", a.name) } else { String::new() }));
                }
                if a.kind != Read {
                    mods.push(format!("{} = {n}", a.name));
                }
                continue;
            }
            if a.kind == Read {
                decls += &format!("  Modelica.Blocks.Interfaces.{k}Output {n} = {inst}.{} \"MTP: {inst}.{}, read\" {at};\n", a.name, a.name);
            } else {
                decls += &format!("  Modelica.Blocks.Interfaces.{k}Input {n}{start} \"MTP: {inst}.{}, written\" {at};\n", a.name);
                mods.push(format!("{} = {n}", a.name));
            }
        }
        attrs.insert("Modifiers".into(), mods.join(", "));
        lifted.push(l);
    }
    for it in items.iter_mut() {
        let Item::Sym { attrs, .. } = it else { continue };
        if let Some((_, v)) = attrs.get("InstName").and_then(|i| give.iter().find(|(n, _)| n == i)) {
            let m = attrs.get("Modifiers").cloned().unwrap_or_default();
            attrs.insert("Modifiers".into(), if m.trim().is_empty() { format!("start = {v}") } else { format!("{m}, start = {v}") });
        }
    }
    if lifted.is_empty() {
        return Ok((text.to_string(), lifted));
    }
    let out = write(&items)?;
    // (the declarations right after the model's head, its description with it: its public part, however
    // its sections after are written)
    let at = model_head_end(&out).ok_or("no model in the text")?;
    Ok((format!("{}{decls}{}", &out[..at], &out[at..]), lifted))
}

/// Where a text's model's head ends: after the line `model Name "its description"` (a description over
/// more lines: after the line that closes it).
fn model_head_end(text: &str) -> Option<usize> {
    let (mut at, mut head, mut quotes) = (0, false, 0);
    for line in text.split_inclusive('\n') {
        let words: Vec<&str> = line.split_whitespace().take_while(|w| matches!(*w, "partial" | "encapsulated" | "model" | "block" | "class")).collect();
        head |= words.iter().any(|w| matches!(*w, "model" | "block" | "class"));
        at += line.len();
        if head {
            quotes += line.matches('"').count() - line.matches("\\\"").count();
            if quotes % 2 == 0 {
                return Some(at);
            }
        }
    }
    None
}

/// A number as the MTP writes it: `0.2`, `50`, not `50.0`.
fn num_text(v: &str) -> String {
    v.parse::<f64>().map_or_else(|_| v.to_string(), |x| if x == x.trunc() && x.abs() < 1e15 { format!("{}", x as i64) } else { format!("{x}") })
}

/// Where the MTP points the POL: the OPC UA server's endpoint, its namespace, and each attribute's node
/// identifier, `{instance}` and `{attribute}` in it (a PLC's: `|var|PLC.Application.GVL_MTP.{instance}.{attribute}`).
pub struct MtpTarget {
    pub endpoint: String,
    pub namespace: String,
    pub ids: String,
}
impl Default for MtpTarget {
    fn default() -> Self {
        MtpTarget { endpoint: "opc.tcp://127.0.0.1:4840".into(), namespace: crate::opcua::NAMESPACE.into(), ids: "{instance}.{attribute}".into() }
    }
}

/// A stable id, a UUID of version 5 (SHA-1) of the PEA's path: the same instance keeps its id through
/// every export, so a recipe that names it stays valid (sheet 1, 8.4).
pub fn gid(path: &[&str]) -> String {
    use sha1::Digest;
    let mut h = sha1::Sha1::new();
    h.update(uuid::Uuid::NAMESPACE_URL.as_bytes());
    h.update(format!("fabelica:{}", path.join(":")).as_bytes());
    let d = h.finalize();
    let mut b = [0u8; 16];
    b.copy_from_slice(&d[..16]);
    uuid::Builder::from_sha1_bytes(b).into_uuid().to_string()
}

/// A time as the AML writes it, UTC to the second: `2026-11-30T21:05:00`.
pub fn utc(t: std::time::SystemTime) -> String {
    let s = t.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let (days, rest) = (s.div_euclid(86400), s.rem_euclid(86400));
    // (the civil date of a day count, Howard Hinnant's days_from_civil inverted)
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}", rest / 3600, rest / 60 % 60, rest % 60)
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The PEA's MTP as AML, CAEX 3.0: the PEA with its CommunicationSet (each block a data assembly, each
/// attribute an OPC UA item of the server, its access as its kind says) and its ServiceSet, whose
/// services, procedures and their parameters and values are an instance hierarchy of their own.
/// `written`: its time, for the document's information (a second export of the same diagram the same).
pub fn aml(pea: &Pea, to: &MtpTarget, written: &str) -> String {
    let p = pea.name.as_str();
    let mut x = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n");
    x += &format!("<CAEXFile xmlns=\"http://www.dke.de/CAEX\" SchemaVersion=\"3.0\" FileName=\"{}.aml\">\n", esc(p));
    x += "  <SuperiorStandardVersion>AutomationML 2.10</SuperiorStandardVersion>\n";
    x += &format!("  <SourceDocumentInformation OriginName=\"fabelica\" OriginID=\"fabelica\" OriginVersion=\"{v}\" LastWritingDateTime=\"{w}\" OriginRelease=\"{v}\" OriginVendor=\"Fab21, Hochschule Düsseldorf\" OriginVendorURL=\"https://github.com/Fab21-Hochschule-Dusseldorf/fabelica\" OriginProjectTitle=\"{p}\" OriginProjectID=\"{p}\" />\n",
        v = env!("CARGO_PKG_VERSION"), w = esc(written), p = esc(p));
    let attr = |name: &str, ty: &str, value: &str, ind: &str| format!("{ind}<Attribute Name=\"{name}\" AttributeDataType=\"{ty}\">\n{ind}  <Value>{}</Value>\n{ind}</Attribute>\n", esc(value));
    x += &format!("  <InstanceHierarchy Name=\"ModuleTypePackage\" ID=\"{}\">\n", gid(&[p, "IH"]));
    x += &format!("    <InternalElement Name=\"{}\" ID=\"{}\" RefBaseSystemUnitPath=\"MTPSUCLib/ModuleTypePackage\">\n", esc(p), gid(&[p]));
    // (the PEA's identity as its PeaInformationLabel gives it, where it has one and says it: its manifest's too)
    let label = |n: &str| pea.blocks.iter().find(|b| b.block.class == "PeaInformationLabel").and_then(|b| b.statics.iter().find(|(s, _)| *s == n)).map(|(_, v)| v.as_str()).filter(|v| !v.is_empty());
    for (n, v) in [("Version", "1.0.0"), ("Description", &format!("{p}, a process equipment assembly made with fabelica")[..]), ("DeviceRevision", label("DeviceRevision").unwrap_or("1.0.0")), ("ManufacturerUri", label("ManufacturerUri").unwrap_or("urn:fabelica")), ("ProductCode", label("ProductCode").unwrap_or(p))] {
        x += &attr(n, "xs:string", v, "      ");
    }
    x += &format!("      <InternalElement Name=\"CommunicationSet\" ID=\"{}\" RefBaseSystemUnitPath=\"MTPSUCLib/CommunicationSet\">\n", gid(&[p, "CommunicationSet"]));
    x += &format!("        <InternalElement Name=\"InstanceList\" ID=\"{}\" RefBaseSystemUnitPath=\"MTPSUCLib/CommunicationSet/InstanceList\">\n", gid(&[p, "InstanceList"]));
    for b in &pea.blocks {
        x += &format!("          <InternalElement Name=\"{}\" ID=\"{}\" RefBaseSystemUnitPath=\"{DA}{}\">\n", esc(&b.name), gid(&[p, &b.name]), b.block.suc);
        // (its TagName and TagDescription: in the MTP alone, static (sheet 3, 2020-09, table 22), no node)
        x += &attr("TagName", "xs:string", &b.name, "            ");
        x += &attr("TagDescription", "xs:string", &b.desc, "            ");
        // (its RefID, the one its service's and its picture's objects name: sheet 1, 8.5)
        x += &attr("RefID", "xs:string", &gid(&[p, &b.name]), "            ");
        for at in b.block.attrs {
            x += &format!("            <Attribute Name=\"{}\" AttributeDataType=\"xs:IDREF\">\n", at.name);
            if let Some((_, v)) = b.statics.iter().find(|(s, _)| *s == at.name) {
                x += &format!("              <DefaultValue>{}</DefaultValue>\n", esc(v));
            }
            x += &format!("              <Value>{}</Value>\n            </Attribute>\n", gid(&[p, &b.name, at.name]));
        }
        x += "          </InternalElement>\n";
    }
    x += "        </InternalElement>\n";
    x += &format!("        <InternalElement Name=\"SourceList\" ID=\"{}\" RefBaseSystemUnitPath=\"MTPSUCLib/CommunicationSet/SourceList\">\n", gid(&[p, "SourceList"]));
    x += &format!("          <InternalElement Name=\"OPCServer\" ID=\"{}\" RefBaseSystemUnitPath=\"MTPCommunicationSUCLib/ServerAssembly/OPCUAServer\">\n", gid(&[p, "OPCServer"]));
    x += &attr("Endpoint", "xs:string", &to.endpoint, "            ");
    for b in &pea.blocks {
        for at in b.block.attrs {
            let id = to.ids.replace("{instance}", &b.name).replace("{attribute}", at.name);
            x += &format!("            <ExternalInterface Name=\"{}.{}\" ID=\"{}\" RefBaseClassPath=\"MTPCommunicationICLib/DataItem/OPCUAItem\">\n", esc(&b.name), at.name, gid(&[p, &b.name, at.name]));
            x += &format!("              <Attribute Name=\"Identifier\" AttributeDataType=\"xs:string\" RefAttributeType=\"MTPCommunicationATLib/OPCUABaseNodeIDType/OPCUAStringNodeIDType\">\n                <Value>{}</Value>\n              </Attribute>\n", esc(&id));
            x += &attr("Namespace", "xs:string", &to.namespace, "              ");
            x += &attr("Access", "xs:unsignedByte", if at.kind == Read { "1" } else { "3" }, "              ");
            x += "            </ExternalInterface>\n";
        }
    }
    x += "          </InternalElement>\n        </InternalElement>\n      </InternalElement>\n";
    // (the ServiceSet: its AspectSetReference names the services' hierarchy, sheet 1, 8.3)
    x += &format!("      <InternalElement Name=\"ServiceSet\" ID=\"{}\" RefBaseSystemUnitPath=\"MTPServiceSUCLib/ServiceSet\">\n", gid(&[p, "ServiceSet"]));
    x += &format!("        <ExternalInterface Name=\"AspectSetReference\" ID=\"{}\" RefBaseClassPath=\"MTPICLib/AspectSetReference\">\n", gid(&[p, "ServiceSet", "ref"]));
    x += &attr("AspectRef", "xs:string", &gid(&[p, "Services"]), "          ");
    x += "        </ExternalInterface>\n      </InternalElement>\n";
    // (the TextSet, where a service has texts: its AspectSetReference names the texts' hierarchy, sheet 4, 9.3.2)
    // (the texts' and the picture's ids by `#…`, which no name has: a block or a part named Texts, HMI or
    // Picture keeps an id of its own)
    let texts = pea.services.iter().any(|s| !s.positions.is_empty() || !s.questions.is_empty());
    if texts {
        x += &format!("      <InternalElement Name=\"TextSet\" ID=\"{}\" RefBaseSystemUnitPath=\"MTPServiceSUCLib/TextSet\">\n", gid(&[p, "#TextSet"]));
        x += &format!("        <ExternalInterface Name=\"AspectSetReference\" ID=\"{}\" RefBaseClassPath=\"MTPICLib/AspectSetReference\">\n", gid(&[p, "#TextSet", "ref"]));
        x += &attr("AspectRef", "xs:string", &gid(&[p, "#Texts"]), "          ");
        x += "        </ExternalInterface>\n      </InternalElement>\n";
    }
    // (the HMISet, where the diagram has a plant: its AspectSetReference names the picture's hierarchy, sheet 2)
    if pea.picture.is_some() {
        x += &format!("      <InternalElement Name=\"HMISet\" ID=\"{}\" RefBaseSystemUnitPath=\"MTPHMISUCLib/HMISet\">\n", gid(&[p, "#HMISet"]));
        x += &format!("        <ExternalInterface Name=\"AspectSetReference\" ID=\"{}\" RefBaseClassPath=\"MTPICLib/AspectSetReference\">\n", gid(&[p, "#HMISet", "ref"]));
        x += &attr("AspectRef", "xs:string", &gid(&[p, "#HMI"]), "          ");
        x += "        </ExternalInterface>\n      </InternalElement>\n";
    }
    x += "    </InternalElement>\n  </InstanceHierarchy>\n";
    x += &format!("  <InstanceHierarchy Name=\"Services\" ID=\"{}\">\n", gid(&[p, "Services"]));
    let member = |s: &str, q: &str, n: &str, path: &str, ind: &str| format!("{ind}<InternalElement Name=\"{}\" ID=\"{}\" RefBaseSystemUnitPath=\"{path}\">\n{}{ind}</InternalElement>\n", esc(n), gid(&[p, "Services", s, q, n]), attr("RefID", "xs:string", &gid(&[p, n]), &format!("{ind}  ")));
    for s in &pea.services {
        x += &format!("    <InternalElement Name=\"{}\" ID=\"{}\" RefBaseSystemUnitPath=\"MTPServiceSUCLib/Service\">\n", esc(&s.name), gid(&[p, "Services", &s.name]));
        x += &attr("RefID", "xs:string", &gid(&[p, &s.name]), "      ");
        for q in &s.procedures {
            x += &format!("      <InternalElement Name=\"{}\" ID=\"{}\" RefBaseSystemUnitPath=\"MTPServiceSUCLib/Service/Procedure\">\n", esc(&q.name), gid(&[p, "Services", &s.name, &q.name]));
            x += &attr("RefID", "xs:string", &gid(&[p, &q.name]), "        ");
            x += &attr("ProcedureID", "xs:unsignedInt", &q.id.to_string(), "        ");
            x += &attr("IsSelfCompleting", "xs:boolean", if q.self_completing { "true" } else { "false" }, "        ");
            for (names, path) in [(&q.params, "MTPServiceSUCLib/ServiceParameter/ProcedureParameter"), (&q.values, "MTPProcessValueSUCLib/ProcessValue/ProcessValueOut"), (&q.inputs, "MTPProcessValueSUCLib/ProcessValue/ProcessValueIn"), (&q.reports, "MTPProcessValueSUCLib/ProcessValue/ReportValue")] {
                for n in names {
                    x += &member(&s.name, &q.name, n, path, "        ");
                }
            }
            x += "      </InternalElement>\n";
        }
        for n in &s.config {
            x += &member(&s.name, "Configuration", n, "MTPServiceSUCLib/ServiceParameter/ConfigurationParameter", "      ");
        }
        // (its texts, by reference: sheet 4, 9.3.15 and 9.3.16)
        for (has, kind, any) in [("HasServicePosition", "Position", !s.positions.is_empty()), ("HasServiceInteraction", "Interaction", !s.questions.is_empty())] {
            if any {
                x += &format!("      <RoleRequirements RefBaseRoleClassPath=\"MTPTextRCLib/HasTextReference/{has}\">\n");
                x += &format!("        <Attribute Name=\"TextRef\" AttributeDataType=\"xs:string\" RefAttributeType=\"MTPTextATLib/TextRefAttributeType\">\n          <Value>{}</Value>\n        </Attribute>\n", gid(&[p, "#Texts", &s.name, kind]));
                x += "      </RoleRequirements>\n";
            }
        }
        x += "    </InternalElement>\n";
    }
    x += "  </InstanceHierarchy>\n";
    // (the texts: each service's position texts and its questions with their answers, each by its number,
    // its Name, from 1: sheet 4, table 58)
    if texts {
        x += &format!("  <InstanceHierarchy Name=\"Texts\" ID=\"{}\">\n", gid(&[p, "#Texts"]));
        let text = |name: &str, id: &str, path: &str, value: &str, inner: &str, ind: &str| {
            format!("{ind}<InternalElement Name=\"{name}\" ID=\"{id}\" RefBaseSystemUnitPath=\"{path}\">\n{}{inner}{ind}</InternalElement>\n", attr("Text", "xs:string", value, &format!("{ind}  ")))
        };
        for s in &pea.services {
            if !s.positions.is_empty() {
                x += &format!("    <InternalElement Name=\"{}Position\" ID=\"{}\" RefBaseSystemUnitPath=\"MTPTextSUCLib/TextDefinition/ServicePosition\">\n", esc(&s.name), gid(&[p, "#Texts", &s.name, "Position"]));
                for (k, t) in s.positions.iter().enumerate() {
                    let n = (k + 1).to_string();
                    x += &text(&n, &gid(&[p, "#Texts", &s.name, "Position", &n]), "MTPTextSUCLib/ServicePosition/PositionText", t, "", "      ");
                }
                x += "    </InternalElement>\n";
            }
            if !s.questions.is_empty() {
                x += &format!("    <InternalElement Name=\"{}Interaction\" ID=\"{}\" RefBaseSystemUnitPath=\"MTPTextSUCLib/TextDefinition/ServiceInteraction\">\n", esc(&s.name), gid(&[p, "#Texts", &s.name, "Interaction"]));
                for (k, (q, answers)) in s.questions.iter().enumerate() {
                    let n = (k + 1).to_string();
                    let inner: String = answers.iter().enumerate().map(|(j, a)| {
                        let m = (j + 1).to_string();
                        text(&m, &gid(&[p, "#Texts", &s.name, "Interaction", &n, &m]), "MTPTextSUCLib/ServiceInteraction/Question/Answer", a, "", "        ")
                    }).collect();
                    x += &text(&n, &gid(&[p, "#Texts", &s.name, "Interaction", &n]), "MTPTextSUCLib/ServiceInteraction/Question", q, &inner, "      ");
                }
                x += "    </InternalElement>\n";
            }
        }
        x += "  </InstanceHierarchy>\n";
    }
    if let Some(pic) = &pea.picture {
        x += &picture_ih(pic, p);
    }
    x += &libraries(&x);
    x + "</CAEXFile>\n"
}

/// The operator picture as its instance hierarchy (sheet 2, as its annex C has one): the picture, its
/// objects with their ports, its lines with theirs, the links of the ports at the picture. A port's X, Y
/// where its line ends, as a linked port's partner has them (sheet 2, table 3).
fn picture_ih(pic: &super::hmi::Picture, p: &str) -> String {
    use super::hmi::Shape;
    let attr = |name: &str, ty: &str, value: &str, ind: &str| format!("{ind}<Attribute Name=\"{name}\" AttributeDataType=\"{ty}\">\n{ind}  <Value>{}</Value>\n{ind}</Attribute>\n", esc(value));
    let num = |v: f64| format!("{}", (v * 10.0).round() / 10.0 + 0.0);
    let port = |id: &str, name: &str, (measure, function): (bool, bool), (px, py): (f64, f64), ind: &str| {
        let (cls, ic) = if function { ("LogicalPort", "InformationFlowConnector") } else if measure { ("MeasurementPoint", "InformationFlowConnector") } else { ("Nozzle", "MassFlowConnector") };
        format!("{ind}<InternalElement Name=\"{}\" ID=\"{id}\" RefBaseSystemUnitPath=\"MTPHMISUCLib/PortObject/{cls}\">\n{}{}{ind}  <ExternalInterface Name=\"Connector\" ID=\"{}\" RefBaseClassPath=\"MTPHMIICLib/ConnectorInterface/{ic}\" />\n{ind}</InternalElement>\n",
            esc(name), attr("X", "xs:double", &num(px), &format!("{ind}  ")), attr("Y", "xs:double", &num(py), &format!("{ind}  ")), gid(&[id, "Connector"]))
    };
    let port_id = |o: &super::hmi::Obj, k: usize| gid(&[p, "#HMI", &o.part, &o.ports[k].name]);
    let line_id = |l: &super::hmi::Line| {
        let (a, b) = (&pic.objects[l.a.0], &pic.objects[l.b.0]);
        gid(&[p, "#HMI", &a.part, &a.ports[l.a.1].name, &b.part, &b.ports[l.b.1].name])
    };
    let mut x = format!("  <InstanceHierarchy Name=\"HMI\" ID=\"{}\">\n", gid(&[p, "#HMI"]));
    x += &format!("    <InternalElement Name=\"{}\" ID=\"{}\" RefBaseSystemUnitPath=\"MTPHMISUCLib/Picture\">\n", esc(p), gid(&[p, "#HMI", "#Picture"]));
    x += &attr("Width", "xs:integer", &pic.width.to_string(), "      ");
    x += &attr("Height", "xs:integer", &pic.height.to_string(), "      ");
    x += &attr("HierarchyLevel", "xs:string", "1", "      ");
    // (an object's name its tag; two showing one data assembly, each its part's: names in the picture are one each)
    let named = |o: &super::hmi::Obj| if pic.objects.iter().filter(|q| q.tag == o.tag).count() > 1 { o.part.clone() } else { o.tag.clone() };
    for o in &pic.objects {
        let (path, centre) = match o.shape {
            Shape::Visual => ("VisualObject", false),
            Shape::Junction => ("TopologyObject/Junction", true),
            Shape::Termination => ("TopologyObject/Termination", true),
        };
        x += &format!("      <InternalElement Name=\"{}\" ID=\"{}\" RefBaseSystemUnitPath=\"MTPHMISUCLib/{path}\">\n", esc(&named(o)), gid(&[p, "#HMI", &o.part]));
        let ind = "        ";
        if centre {
            // (a topology object: where it is, its centre; a termination's partner in another picture: none)
            x += &attr("X", "xs:double", &num(o.x + o.w / 2.0), ind);
            x += &attr("Y", "xs:double", &num(o.y + o.h / 2.0), ind);
            if o.shape == Shape::Termination {
                x += &attr("RefID", "xs:string", "", ind);
            }
        } else {
            for (n, v) in [("Width", o.w), ("Height", o.h), ("X", o.x), ("Y", o.y), ("Rotation", o.rot)] {
                x += &attr(n, "xs:double", &num(v), ind);
            }
            // (no view of a part of its data, no eCl@ss class yet; its data assembly's RefID, a static one none)
            for n in ["ViewType", "eClassVersion", "eClassClassificationClass", "eClassIRDI"] {
                x += &attr(n, "xs:string", "", ind);
            }
            x += &attr("RefID", "xs:string", &o.link.as_ref().map_or(String::new(), |l| gid(&[p, l])), ind);
        }
        for (k, q) in o.ports.iter().enumerate() {
            x += &port(&port_id(o, k), &q.name, (q.measure, q.function), (q.x, q.y), ind);
        }
        x += "      </InternalElement>\n";
    }
    for l in &pic.lines {
        let (a, b) = (&pic.objects[l.a.0], &pic.objects[l.b.0]);
        let name = format!("{}.{} {}.{}", named(a), a.ports[l.a.1].name, named(b), b.ports[l.b.1].name);
        let (cls, ends) = if l.function { ("FunctionLine", ["Start", "End"]) } else if l.measure { ("MeasurementLine", ["Start", "End"]) } else { ("Pipe", ["Nozzle1", "Nozzle2"]) };
        let id = line_id(l);
        x += &format!("      <InternalElement Name=\"{}\" ID=\"{id}\" RefBaseSystemUnitPath=\"MTPHMISUCLib/Connection/{cls}\">\n", esc(&name));
        x += &attr("Edgepath", "xs:string", &l.path.iter().map(|(u, v)| format!("{},{}", num(*u), num(*v))).collect::<Vec<_>>().join(";"), "        ");
        let (first, last) = (l.path[0], l.path[l.path.len() - 1]);
        x += &port(&gid(&[&id, ends[0]]), ends[0], (l.measure, l.function), first, "        ");
        x += &port(&gid(&[&id, ends[1]]), ends[1], (l.measure, l.function), last, "        ");
        x += "      </InternalElement>\n";
    }
    // (the links: each line's ends to the ports they meet, at the picture, sheet 2, table 2)
    for (k, l) in pic.lines.iter().enumerate() {
        let id = line_id(l);
        let ends = if l.measure || l.function { ["Start", "End"] } else { ["Nozzle1", "Nozzle2"] };
        for (j, (o, q)) in [l.a, l.b].into_iter().enumerate() {
            x += &format!("      <InternalLink Name=\"Link{}\" ID=\"{}\" RefPartnerSideA=\"{}:Connector\" RefPartnerSideB=\"{}:Connector\" />\n",
                2 * k + j + 1, gid(&[&id, "link", ends[j]]), port_id(&pic.objects[o], q), gid(&[&id, ends[j]]));
        }
    }
    x += "    </InternalElement>\n  </InstanceHierarchy>\n";
    x
}

/// The classes a document names, as class libraries in it: each path's classes nested as the path has them
/// (`MTPDataObjectSUCLib/DataAssembly/IndicatorElement/AnaView`), a data assembly's with its attributes and
/// below its parent (RefBaseClassPath), so that an AutomationML tool resolves every path. Interface, system
/// unit and attribute type libraries in the order CAEX 3.0 has them.
fn libraries(doc: &str) -> String {
    use std::collections::BTreeMap;
    #[derive(Default)]
    struct Class(BTreeMap<String, Class>);
    let mut out = String::new();
    // (in CAEX 3.0's order: interface classes, role classes, system unit classes, attribute types)
    for (refer, lib, class) in [("RefBaseClassPath", "InterfaceClassLib", "InterfaceClass"), ("RefBaseRoleClassPath", "RoleClassLib", "RoleClass"), ("RefBaseSystemUnitPath", "SystemUnitClassLib", "SystemUnitClass"), ("RefAttributeType", "AttributeTypeLib", "AttributeType")] {
        let mut libs: BTreeMap<String, Class> = BTreeMap::new();
        for part in doc.split(&format!(" {refer}=\"")).skip(1) {
            let path = &part[..part.find('"').unwrap_or(0)];
            let mut parts = path.split('/');
            let Some(name) = parts.next().filter(|n| !n.is_empty()) else { continue };
            let mut at = libs.entry(name.to_string()).or_default();
            for p in parts {
                at = at.0.entry(p.to_string()).or_default();
            }
        }
        fn write(out: &mut String, path: &str, kind: &str, name: &str, c: &Class, ind: usize) {
            let pad = " ".repeat(ind);
            let full = format!("{path}/{name}");
            // (a data assembly's class: below its parent, with its attributes, those of its table's first block)
            let block = full.strip_prefix(DA).and_then(|suc| BLOCKS.iter().find(|b| b.suc == suc));
            let base = if full.starts_with(DA) { format!(" RefBaseClassPath=\"{path}\"") } else { String::new() };
            *out += &format!("{pad}<{kind} Name=\"{}\"{base}>\n", esc(name));
            // (every data assembly's TagName and TagDescription, static, at their base: table 22)
            if full == DA.trim_end_matches('/') {
                *out += &format!("{pad}  <Attribute Name=\"TagName\" AttributeDataType=\"xs:string\" />\n{pad}  <Attribute Name=\"TagDescription\" AttributeDataType=\"xs:string\" />\n");
            }
            for a in block.map_or(&[][..], |b| b.attrs) {
                *out += &format!("{pad}  <Attribute Name=\"{}\" AttributeDataType=\"xs:IDREF\" />\n", a.name);
            }
            for (n, child) in &c.0 {
                write(out, &full, kind, n, child, ind + 2);
            }
            *out += &format!("{pad}</{kind}>\n");
        }
        for (name, c) in &libs {
            out += &format!("  <{lib} Name=\"{}\">\n", esc(name));
            for (n, child) in &c.0 {
                write(&mut out, name, class, n, child, 4);
            }
            out += &format!("  </{lib}>\n");
        }
    }
    out
}

/// The MTP proper: an OPC package (a zip, its entries stored, their times fixed: the same AML the same
/// bytes) with the AML as its root document, `manifest.aml` (sheet 1, 11).
pub fn mtp_package(aml: &str) -> Result<Vec<u8>, String> {
    use std::io::Write;
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored).last_modified_time(zip::DateTime::default());
    let files = [
        ("[Content_Types].xml", "<?xml version=\"1.0\" encoding=\"utf-8\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"aml\" ContentType=\"model/vnd.automationml+xml\"/><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/></Types>"),
        ("_rels/.rels", "<?xml version=\"1.0\" encoding=\"utf-8\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Type=\"http://schemas.automationml.org/container/relationship/RootDocument\" Target=\"/manifest.aml\" Id=\"R1\"/></Relationships>"),
        ("manifest.aml", aml),
    ];
    for (n, t) in files {
        z.start_file(n, opt).map_err(|e| e.to_string())?;
        z.write_all(t.as_bytes()).map_err(|e| e.to_string())?;
    }
    Ok(z.finish().map_err(|e| e.to_string())?.into_inner())
}

/// A diagram's MTP written into `out`: `<Model>.mtp` and `<Model>.aml`; the files.
pub fn export_mtp(text: &str, dir: Option<&std::path::Path>, libs: &[std::path::PathBuf], to: &MtpTarget, written: &str, out: &std::path::Path) -> Result<Vec<std::path::PathBuf>, String> {
    let pea = pea_of(text, dir, libs)?;
    if pea.services.is_empty() {
        return Err(format!("{}: no service of Fabelica.Automation.MTP in it, no PEA to describe", pea.name));
    }
    let doc = aml(&pea, to, written);
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let (m, a) = (out.join(format!("{}.mtp", pea.name)), out.join(format!("{}.aml", pea.name)));
    std::fs::write(&m, mtp_package(&doc)?).map_err(|e| format!("{}: {e}", m.display()))?;
    std::fs::write(&a, &doc).map_err(|e| format!("{}: {e}", a.display()))?;
    // (its type plate's types for the PLC's information model, VDI/VDE/NAMUR 2658-5.1: the sheet's and the PEA's own)
    let (v, n) = (out.join(super::nodeset::VDI_FILE), out.join(format!("{}.NodeSet2.xml", pea.name)));
    std::fs::write(&v, super::nodeset::vdi()).map_err(|e| format!("{}: {e}", v.display()))?;
    std::fs::write(&n, super::nodeset::pea(&pea.name)).map_err(|e| format!("{}: {e}", n.display()))?;
    Ok(vec![m, a, v, n])
}

/// A block's structure on the PLC: its attributes in their MTP types, named as its data object.
pub fn struct_name(b: &Block) -> String {
    format!("MTP_{}", b.suc.rsplit('/').next().unwrap_or(b.class))
}

/// The function block's inputs or outputs as its Structured Text declares them (a parameter not: it
/// has its default): (name, type).
fn fb_vars(st: &str, fb: &str, section: &str) -> Vec<(String, String)> {
    let Some(body) = st.split(&format!("FUNCTION_BLOCK {fb}\n")).nth(1) else { return vec![] };
    let Some(sec) = body.split(&format!("{section}\n")).nth(1) else { return vec![] };
    sec.lines().take_while(|l| l.trim() != "END_VAR" && l.trim() != "(* parameters *)").filter_map(|l| l.trim().strip_suffix(';')?.split_once(" : ")).map(|(n, t)| (n.to_string(), t.split(" := ").next().unwrap_or(t).to_string())).collect()
}

/// The frame of a PEA on a PLC, in Structured Text: each block's structure as a TYPE, and the program
/// `<fb>_PEA` that holds a structure of each block (the variables the PLC's OPC UA server gives the POL,
/// the nodes of the MTP), calls the function block once a cycle with them and with the plant's signals
/// (to be mapped to their channels), and acknowledges as the guideline has it (sheet 4, tables 13 and
/// 16): a command, an Apply, a mode's request back to 0 once the cycle has taken it; the procedure
/// chosen back to 0 as its service starts. The function block's integers are DINT, its reals LREAL:
/// converted to and from the MTP's types.
pub fn frame_st(st: &str, fb: &str, lifted: &[Lifted]) -> String {
    let lifted: Vec<&Lifted> = lifted.iter().filter(|l| !l.block.attrs.is_empty()).collect();
    let mut out = String::new();
    let mut made: Vec<String> = vec![];
    for l in &lifted {
        let s = struct_name(l.block);
        if made.contains(&s) {
            continue;
        }
        out += &format!("TYPE {s} :\nSTRUCT\n");
        // (its fields by their names, as ST compares them, case aside: matiec finds an initial
        // value's field (`(VWHLim := 1.7)`) by a binary search over the fields as declared)
        let mut attrs: Vec<&Attr> = l.block.attrs.iter().collect();
        attrs.sort_by_key(|a| a.name.to_uppercase());
        for a in attrs {
            // (a text a STRING of IEC's default length, 80 characters on most PLCs: iec2c takes no length
            // in a structure's field)
            out += &format!("    {} : {};\n", a.name, a.ty);
        }
        out += "END_STRUCT;\nEND_TYPE\n\n";
        made.push(s);
    }
    let ours: Vec<String> = lifted.iter().flat_map(|l| l.block.attrs.iter().filter(|a| a.ty != "STRING").map(|a| l.signal(a))).collect();
    let (ins, outs) = (fb_vars(st, fb, "VAR_INPUT"), fb_vars(st, fb, "VAR_OUTPUT"));
    // (the block's own signals, Error and NanSignal, no plant's: read at pea.Error, pea.NanSignal)
    let plant = |v: &Vec<(String, String)>| v.iter().filter(|(n, _)| !ours.contains(n) && n != "Error" && n != "NanSignal").cloned().collect::<Vec<_>>();
    let (pin, pout) = (plant(&ins), plant(&outs));
    // (its instance's name clear of the blocks' and the plant's, numbered: IEC 61131-3 ends no name
    // with an underscore)
    let taken: Vec<String> = lifted.iter().map(|l| l.inst.to_ascii_lowercase()).chain(pin.iter().chain(&pout).map(|(n, _)| n.to_ascii_lowercase())).collect();
    let mut ctl = "pea".to_string();
    for k in 2.. {
        if !taken.contains(&ctl) && !ctl.eq_ignore_ascii_case(fb) {
            break;
        }
        ctl = format!("pea{k}");
    }
    let into = |ty: &str, x: String| match ty {
        "DWORD" | "BYTE" | "INT" => format!("{ty}_TO_DINT({x})"),
        "REAL" => format!("REAL_TO_LREAL({x})"),
        _ => x,
    };
    let from = |ty: &str, x: String| match ty {
        "DWORD" | "BYTE" | "INT" => format!("DINT_TO_{ty}({x})"),
        "REAL" => format!("LREAL_TO_REAL({x})"),
        _ => x,
    };
    // (its variables, the MTP's nodes, read and written by the POL: given to the OPC UA server by a symbol
    // configuration where the IDE has one; a tool without the pragma leaves it alone)
    out += &format!("{{attribute 'symbol' := 'readwrite'}}\nPROGRAM {fb}_PEA\nVAR\n    {ctl} : {fb};\n");
    for l in &lifted {
        // (what the POL may change, at its start until it does: the structure's initial value)
        // (a REAL's number with its point, as the ST writes one: a strict compiler takes no `100` or `1e3`
        // for it there)
        let real = |a: &str| l.block.attrs.iter().any(|x| x.name == a && x.ty == "REAL");
        let text = |a: &str| l.block.attrs.iter().any(|x| x.name == a && x.ty == "STRING");
        // (a text an ST literal: its $ and ' escaped as $$ and $', a line break or tab as $N, $R, $T: the
        // declaration on one line)
        let init: Vec<String> = l.starts.iter().map(|(a, v)| format!("{a} := {}", if text(a) { format!("'{}'", v.replace('$', "$$").replace('\'', "$'").replace('\n', "$N").replace('\r', "$R").replace('\t', "$T")) } else if v == "true" || v == "false" { v.to_uppercase() } else if let Some(r) = v.parse::<f64>().ok().filter(|_| real(a)).and_then(|f| crate::st::real(f).ok()) { r } else { v.clone() })).collect();
        let init = if init.is_empty() { String::new() } else { format!(" := ({})", init.join(", ")) };
        out += &format!("    {} : {}{init};\n", l.inst, struct_name(l.block));
    }
    for (n, t) in pin.iter().chain(&pout) {
        out += &format!("    {n} : {t};\n");
    }
    out += "END_VAR\n";
    out += "(* The PEA's frame, a cycle: the POL's requests from the structures (the MTP's nodes) and the plant's\n   signals into the block; its states and values back; what the POL wrote as a pulse taken *)\n";
    let mut args: Vec<String> = lifted.iter().flat_map(|l| l.block.attrs.iter().filter(|a| a.kind != Read && a.ty != "STRING").map(|a| format!("{} := {}", l.signal(a), into(a.ty, format!("{}.{}", l.inst, a.name))))).collect();
    args.extend(pin.iter().map(|(n, _)| format!("{n} := {n}")));
    out += &format!("{ctl}({});\n", args.join(",\n    "));
    out += &format!("IF NOT {ctl}.Error THEN\n");
    for l in &lifted {
        for a in l.block.attrs.iter().filter(|a| a.kind == Read && a.ty != "STRING") {
            out += &format!("    {}.{} := {};\n", l.inst, a.name, from(a.ty, format!("{ctl}.{}", l.signal(a))));
        }
    }
    for (n, _) in &pout {
        out += &format!("    {n} := {ctl}.{n};\n");
    }
    // (after a call that went through only: a failed one took nothing, its next is to take them. One call
    // suffices: the export holds every MTP block's Ts to the task's cycle (export.rs), so each block samples in
    // every call, a synced parameter the service's ParamApply too; the virtual PEA, whose blocks may differ,
    // holds such a pulse for the slowest, `mark`)
    out += "END_IF;\n(* Acknowledged after a call that went through: a pulse once its cycle has taken it; the procedure\n   chosen as its service starts *)\n";
    out += &format!("IF NOT {ctl}.Error THEN\n");
    for l in &lifted {
        for a in l.block.attrs.iter().filter(|a| a.kind == Pulse) {
            out += &format!("    {}.{} := {};\n", l.inst, a.name, if a.ty == "BOOL" { "FALSE" } else { "0" });
        }
        let acks: Vec<&Attr> = l.block.attrs.iter().filter(|a| a.kind == AckAtStart).collect();
        if !acks.is_empty() {
            // (the choice the service started with, its ProcedureCur: one the POL made since, while it is
            // Starting, stays for its next start)
            let attr = |n: &str| l.signal(l.block.attrs.iter().find(|a| a.name == n).unwrap());
            for a in acks {
                out += &format!("    IF {ctl}.{} = 8 AND {}.{} = DINT_TO_DWORD({ctl}.{}) THEN\n        {}.{} := 0;\n    END_IF;\n", attr("StateCur"), l.inst, a.name, attr("ProcedureCur"), l.inst, a.name);
            }
        }
    }
    out + "END_IF;\nEND_PROGRAM\n"
}

/// A virtual PEA's texts on fabelica's OPC UA server: each text attribute's node (`Feed.VState0`, as the
/// MTP names it), its value (its block's parameter's), whether the POL may write it (the
/// PeaInformationLabel's AssetId …). No signals of the run: GALEC and the run's inputs know no strings.
pub fn texts(lifted: &[Lifted]) -> Vec<(String, String, bool)> {
    lifted.iter().flat_map(|l| l.block.attrs.iter().filter(|a| a.ty == "STRING").map(move |a| {
        (format!("{}.{}", l.inst, a.name), l.starts.iter().find(|(n, _)| *n == a.name).map(|(_, v)| v.clone()).unwrap_or_default(), a.kind != Read)
    })).collect()
}

/// A virtual PEA's attribute on fabelica's OPC UA server: its node (`Filling.CommandExt`, as the MTP
/// names it), its MTP type, its kind, its block's instance.
#[derive(Clone, Debug, Default)]
pub struct MtpNode {
    pub node: String,
    pub ty: &'static str,
    pub kind: AttrKind,
    pub inst: String,
    /// its block's cycle, Ts: a pulse is acknowledged once one has taken it
    pub ts: f64,
}

/// A diagram run as a virtual PEA (fabelica its OPC UA server): its MTP blocks' attributes lifted to its
/// top level, the run's inputs and outputs, what the POL writes in place of what the diagram gives (a
/// recipe scripted there); and each block's cycle, Ts, by its instance (a pulse is acknowledged once its
/// block's cycle has taken it). None: no MTP blocks in it.
pub fn lift_for_run(items: &[Item], dir: Option<&std::path::Path>, libs: &[std::path::PathBuf]) -> Result<Option<(Vec<Item>, Vec<Lifted>, Vec<(String, f64)>)>, String> {
    // (a recipe in its diagram left out: served, the POL calls its procedures)
    let text = write(items)?;
    let items = &super::recipe::without_recipe(items, &MoLib::for_dir(dir, libs), &scope_of(&text)).0;
    let text = write(items)?;
    let (lifted_text, lifted) = lifted(&text, dir, libs)?;
    if lifted.is_empty() {
        return Ok(None);
    }
    // (each sampled block's Ts as given, else its default, 0.1 s; a view has none: no 0.1 s of its own
    // for `mark`'s slowest block to take)
    let ts = items.iter().filter_map(|it| match it {
        Item::Sym { attrs, .. } if lifted.iter().any(|l| attrs.get("InstName") == Some(&l.inst) && l.block.ts) => {
            let inst = attrs.get("InstName")?.clone();
            Some(block_ts(&inst, attrs.get("Modifiers").map_or("", |m| m.as_str())).map(|t| (inst, t)))
        }
        _ => None,
    }).collect::<Result<Vec<_>, String>>()?;
    Ok(Some((load(&lifted_text), lifted, ts)))
}

/// An MTP block's cycle, Ts, as its modifiers give it or as its class does (0.1 s): a number, as the PEA's
/// acknowledgements are timed by it (an expression, a parameter's name: said, not guessed).
pub fn block_ts(inst: &str, mods: &str) -> Result<f64, String> {
    match top_level(mods).into_iter().find_map(|(a, b)| match mod_parts(mods[a..b].trim()) {
        ("Ts", _, Some(v)) => Some(v.trim().to_string()),
        _ => None,
    }) {
        None => Ok(0.1),
        Some(v) => v.parse::<f64>().ok().filter(|t| *t > 0.0 && t.is_finite()).ok_or_else(|| format!("{inst}: its Ts is `{v}`: an MTP block's cycle is a number of seconds, the PEA's cycle (its acknowledgements are timed by it)")),
    }
}

/// The run's signals that are lifted attributes told so: their nodes as the MTP names them, their
/// blocks' cycles (`ts`, by instance).
pub fn mark(signals: &mut [Signal], lifted: &[Lifted], ts: &[(String, f64)]) {
    for s in signals.iter_mut() {
        if let Some((l, a)) = lifted.iter().flat_map(|l| l.block.attrs.iter().map(move |a| (l, a))).find(|(l, a)| l.signal(a) == s.name) {
            let cycle = ts.iter().find(|(i, _)| *i == l.inst).map_or(0.1, |(_, t)| *t);
            // (a service-wide apply, ProcParamApplyExt …: its synced parameters take it at their own Ts, so it
            // is held for the slowest block's cycle, not its service's alone)
            // ponytail: the slowest of all the PEA's blocks, its own synced parameters' if that ever matters
            let cycle = if l.block.class == "Service" && a.name.contains("ParamApply") { ts.iter().map(|(_, t)| *t).fold(cycle, f64::max) } else { cycle };
            s.mtp = Some(MtpNode { node: format!("{}.{}", l.inst, a.name), ty: a.ty, kind: a.kind, inst: l.inst.clone(), ts: cycle });
            s.node = Some(format!("{}.{}", l.inst, a.name));
        }
    }
}

/// A POL's write not yet acknowledged: the signal's index, the value it wrote, the sample instant
/// after which a cycle has taken it (None until a tick has been seen since the write).
#[derive(Clone, Debug, PartialEq)]
pub struct Pending {
    pub sig: usize,
    pub value: f64,
    pub due: Option<f64>,
    /// (a procedure chosen: its service seen Idle since the write, so that its next start is a new one)
    pub idle_seen: bool,
}

/// What to acknowledge after a tick of a virtual PEA at time `t` (its signals' values `values`), as the
/// guideline has it (sheet 4, tables 13 and 16): a pulse the POL wrote, once its block's next sample
/// instant after the first tick seen since the write has passed (its cycle, MtpNode::ts) and only if it is
/// still the value written (a newer one is the POL's next command, not this one); a procedure chosen
/// (AckAtStart) once its service has started with it after the write (its ProcedureCur the choice). The
/// signals to set back to 0; `pending` kept up to date.
// (counted from the tick seen, not from the write, whose time in the run the server does not know: a
// pulse is never cleared before its block has taken it, but may be taken a cycle twice, which changes
// nothing: every command leads to a state that takes it no more, Start to Starting, Pause to Pausing;
// an Apply and a mode's request taken twice are as taken once)
pub fn acknowledged(signals: &[Signal], pending: &mut Vec<Pending>, t: f64, values: &[f64]) -> Vec<usize> {
    let mut out = vec![];
    let of = |inst: &str, attr: &str| signals.iter().position(|q| q.mtp.as_ref().is_some_and(|n| n.inst == inst && n.node.ends_with(attr))).and_then(|k| values.get(k)).copied();
    pending.retain_mut(|p| {
        let Some(m) = signals.get(p.sig).and_then(|s| s.mtp.as_ref()) else { return false };
        // (a procedure chosen: once its service has started with it after the write, a Starting seen, or out
        // of an Idle seen since the write, however briefly the reports showed Starting, a cycle a fast pace
        // passes between two of them; its ProcedureCur the choice, not a newer one written since)
        // (one the POL writes again while its service is Starting with that very procedure is taken back too:
        // Starting is when the guideline has it acknowledged, and the block keeps it as its ProcedureReq for the
        // next start all the same; waiting for a Starting the write is seen before would leave the common
        // procedure-and-Start written at once unacknowledged)
        if m.kind == AttrKind::AckAtStart {
            let (state, cur) = (of(&m.inst, ".StateCur"), of(&m.inst, ".ProcedureCur"));
            if state == Some(16.0) {
                p.idle_seen = true;
                return true;
            }
            let v = values.get(p.sig).copied();
            if v == Some(p.value) && cur == v && (state == Some(8.0) || p.idle_seen) {
                out.push(p.sig);
                return false;
            }
            return true;
        }
        let ts = m.ts;
        let Some(due) = p.due else {
            // (the next sample instant after this tick: the input is there before that step. A service-wide
            // apply, its ts the slowest block's (`mark`): a whole cycle of it, as a synced parameter of a Ts that
            // does not divide it, 0.2 s beside 0.5, may sample after the slowest one's next instant)
            p.due = Some(if m.node.rsplit('.').next().is_some_and(|a| a.contains("ParamApply")) { t + ts } else { ((t / ts + 1e-9).floor() + 1.0) * ts });
            return true;
        };
        if t + 1e-9 < due {
            return true;
        }
        if values.get(p.sig) == Some(&p.value) {
            out.push(p.sig);
        }
        false
    });
    out
}
