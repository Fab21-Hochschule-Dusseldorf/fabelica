//! Modelica diagrams (`.mo`): a model's placed components and its connections as items, the rest
//! of the file as raw text, written back changing only what was edited; and symbols of library
//! classes drawn from their Icon annotations.
//!
//! Canvas units: 1 Modelica unit = 8, y downward (the usual 2-unit Modelica grid is nomospice's 16). A
//! class's icon (±100) is drawn at ±80, the size of a component placed with extent ±10.

use crate::schematic::{xform, Item, Pin, SymbolDef};
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

// Its parts, each using those before it: the text read (syntax), a diagram loaded and written
// (diagram), SPICE blocks, the classes it can name (molib), its edits (edit), what the compiler gets
// (prepare); then what is done with that: checks, runs, class files, linearization, the code
// export, and previews (small runs). All of them one namespace, `modelica::`.
mod syntax;
mod diagram;
mod spice_block;
mod mcu_block;
mod molib;
mod edit;
mod prepare;
mod check;
mod run;
mod cases;
mod cosim;
mod flow;
mod mqtt;
mod requirements;
mod induct;
mod falsify;
mod lti;
mod lyap;
mod llm;
mod prove;
mod vacuity;
pub use requirements::{requirement_verdicts, Verdict};
pub use llm::{api_base as llm_api_base, profile_path as llm_profile_path};
pub use prove::{parse_range, prove_json, ProveAsk, TELL as PROVE_TELL};
mod structure;
pub use mqtt::Broker;
pub use structure::structure_json;
mod convex;
mod shape;
mod scad;
mod occ;
mod class_file;
mod linearize;
mod export;
mod fmu;
mod fmu_embedded;
mod fmu_block;
mod cc;
pub use cc::{compiler_check, compiler_in_use, compiler_setting, compilers_found, download_zig, set_compiler, zig_offer, ZIG_VERSION};
pub use fmu_block::FmuSpec;
mod sequence;
mod guard;
mod recipe;
mod preview;
mod libs;
pub mod mtp;
pub mod hmi;
pub mod nodeset;
#[cfg(test)]
pub(crate) mod tests;

pub use syntax::*;
pub use diagram::*;
pub use spice_block::*;
pub use mcu_block::{kill_chips, mcu_config, mcu_files, set_mcu_config, setup_vscode, McuSpec};
use mcu_block::{node, read_mcu, McuStepper};
pub use molib::*;
pub use edit::*;
pub use prepare::*;
pub use check::*;
pub use run::*;
pub use cases::run_tests;
pub use flow::{Workpiece, WorkpieceClass, flow_stats, replications_summary, workpiece_looks, workpieces};
pub use class_file::*;
pub use flow::scad_look;
pub use occ::export as shape_export;
pub use linearize::*;
pub use export::*;
pub use fmu::export_fmu;
pub use fmu_embedded::export_embedded_fmu;
pub use preview::*;
pub use libs::*;
pub use recipe::{export_batchml, recipe_note, recipe_served_note};

const K: f64 = 8.0;

/// The bundled process library.
pub const FABELICA_LIB: &str = include_str!("../modelica/Fabelica/package.mo");

/// The bundled library's files beside its package.mo (`modelica://Fabelica/Resources/…`): the looks
/// of its Handling parts, and the palette its symbols' colors are roles of (ISA-101, #24).
pub const FABELICA_RESOURCES: [(&str, &str); 32] = [
    ("Resources/Palette/isa101.json", include_str!("../modelica/Fabelica/Resources/Palette/isa101.json")),
    ("Resources/Handling/Conveyor.scad", include_str!("../modelica/Fabelica/Resources/Handling/Conveyor.scad")),
    ("Resources/Handling/Profile.scad", include_str!("../modelica/Fabelica/Resources/Handling/Profile.scad")),
    ("Resources/Handling/WiringDuct.scad", include_str!("../modelica/Fabelica/Resources/Handling/WiringDuct.scad")),
    ("Resources/Handling/Tank.scad", include_str!("../modelica/Fabelica/Resources/Handling/Tank.scad")),
    ("Resources/Handling/Fittings.scad", include_str!("../modelica/Fabelica/Resources/Handling/Fittings.scad")),
    ("Resources/Handling/Cylinder.scad", include_str!("../modelica/Fabelica/Resources/Handling/Cylinder.scad")),
    ("Resources/Handling/Swivel.scad", include_str!("../modelica/Fabelica/Resources/Handling/Swivel.scad")),
    ("Resources/Handling/Gripper.scad", include_str!("../modelica/Fabelica/Resources/Handling/Gripper.scad")),
    ("Resources/Handling/LinearAxis.scad", include_str!("../modelica/Fabelica/Resources/Handling/LinearAxis.scad")),
    ("Resources/Handling/RotaryTable.scad", include_str!("../modelica/Fabelica/Resources/Handling/RotaryTable.scad")),
    ("Resources/Handling/WorkpieceSource.scad", include_str!("../modelica/Fabelica/Resources/Handling/WorkpieceSource.scad")),
    ("Resources/Handling/WorkpieceSink.scad", include_str!("../modelica/Fabelica/Resources/Handling/WorkpieceSink.scad")),
    ("Resources/Handling/LightBarrier.scad", include_str!("../modelica/Fabelica/Resources/Handling/LightBarrier.scad")),
    ("Resources/Handling/Station.scad", include_str!("../modelica/Fabelica/Resources/Handling/Station.scad")),
    ("Resources/Handling/Buffer.scad", include_str!("../modelica/Fabelica/Resources/Handling/Buffer.scad")),
    ("Resources/Handling/Workers.scad", include_str!("../modelica/Fabelica/Resources/Handling/Workers.scad")),
    ("Resources/Handling/Stopper.scad", include_str!("../modelica/Fabelica/Resources/Handling/Stopper.scad")),
    ("Resources/Handling/Bottle.scad", include_str!("../modelica/Fabelica/Resources/Handling/Bottle.scad")),
    ("Resources/Handling/Filler.scad", include_str!("../modelica/Fabelica/Resources/Handling/Filler.scad")),
    ("Resources/Handling/StarWheel.scad", include_str!("../modelica/Fabelica/Resources/Handling/StarWheel.scad")),
    ("Resources/Handling/LeadIn.scad", include_str!("../modelica/Fabelica/Resources/Handling/LeadIn.scad")),
    ("Resources/Handling/Channel.scad", include_str!("../modelica/Fabelica/Resources/Handling/Channel.scad")),
    ("Resources/Handling/GuideRing.scad", include_str!("../modelica/Fabelica/Resources/Handling/GuideRing.scad")),
    ("Resources/Handling/Plate.scad", include_str!("../modelica/Fabelica/Resources/Handling/Plate.scad")),
    ("Resources/Handling/Guide.scad", include_str!("../modelica/Fabelica/Resources/Handling/Guide.scad")),
    ("Resources/Handling/Proximity.scad", include_str!("../modelica/Fabelica/Resources/Handling/Proximity.scad")),
    ("Resources/Handling/Camera.scad", include_str!("../modelica/Fabelica/Resources/Handling/Camera.scad")),
    ("Resources/Handling/Rfid.scad", include_str!("../modelica/Fabelica/Resources/Handling/Rfid.scad")),
    ("Resources/Handling/Cap.scad", include_str!("../modelica/Fabelica/Resources/Handling/Cap.scad")),
    ("Resources/Handling/Fab21Cap.scad", include_str!("../modelica/Fabelica/Resources/Handling/Fab21Cap.scad")),
    ("Resources/Handling/MobileRobot.scad", include_str!("../modelica/Fabelica/Resources/Handling/MobileRobot.scad")),
];

/// The bundled library's files, package.mo first, by their paths in its folder.
pub fn fabelica_files() -> impl Iterator<Item = (&'static str, &'static str)> {
    std::iter::once(("package.mo", FABELICA_LIB)).chain(FABELICA_RESOURCES)
}

/// The Fabelica library's examples, examples/*.mo, in the order they came (the tests index them so;
/// a new one goes at the end). Their themes and titles: [example_index].
pub const EXAMPLES: [(&str, &str); 95] = [
    ("TankWithPlc", include_str!("../../examples/TankWithPlc.mo")),
    ("ProductCooler", include_str!("../../examples/ProductCooler.mo")),
    ("TankTransfer", include_str!("../../examples/TankTransfer.mo")),
    ("PressureReducingStation", include_str!("../../examples/PressureReducingStation.mo")),
    ("SteamBoiler", include_str!("../../examples/SteamBoiler.mo")),
    ("LevelControl", include_str!("../../examples/LevelControl.mo")),
    ("HeatPump", include_str!("../../examples/HeatPump.mo")),
    ("LevelControlFeedforward", include_str!("../../examples/LevelControlFeedforward.mo")),
    ("SplitRangeTemperature", include_str!("../../examples/SplitRangeTemperature.mo")),
    ("FlowControlWithOverride", include_str!("../../examples/FlowControlWithOverride.mo")),
    ("RatioControl", include_str!("../../examples/RatioControl.mo")),
    ("TwoPointTemperature", include_str!("../../examples/TwoPointTemperature.mo")),
    ("TemperedWaterStation", include_str!("../../examples/TemperedWaterStation.mo")),
    ("FlowMeasuringRun", include_str!("../../examples/FlowMeasuringRun.mo")),
    ("SemiBatchReactor", include_str!("../../examples/SemiBatchReactor.mo")),
    ("GasTurbine", include_str!("../../examples/GasTurbine.mo")),
    ("OilCooler", include_str!("../../examples/OilCooler.mo")),
    ("DistillationColumn", include_str!("../../examples/DistillationColumn.mo")),
    ("PumpDryRunProtection", include_str!("../../examples/PumpDryRunProtection.mo")),
    ("HeaterTrip2oo3", include_str!("../../examples/HeaterTrip2oo3.mo")),
    ("BatchSequence", include_str!("../../examples/BatchSequence.mo")),
    ("TemperatureTransmitter", include_str!("../../examples/TemperatureTransmitter.mo")),
    ("LevelControlNoisy", include_str!("../../examples/LevelControlNoisy.mo")),
    ("HotWaterStorage", include_str!("../../examples/HotWaterStorage.mo")),
    ("RoomHeating", include_str!("../../examples/RoomHeating.mo")),
    ("DistrictHeatingLine", include_str!("../../examples/DistrictHeatingLine.mo")),
    ("BuildingWaterSupply", include_str!("../../examples/BuildingWaterSupply.mo")),
    ("CoolingWaterLoop", include_str!("../../examples/CoolingWaterLoop.mo")),
    ("AirSourceHeatPump", include_str!("../../examples/AirSourceHeatPump.mo")),
    ("HybridHeating", include_str!("../../examples/HybridHeating.mo")),
    ("LevelMPC", include_str!("../../examples/LevelMPC.mo")),
    ("LevelLinearMPC", include_str!("../../examples/LevelLinearMPC.mo")),
    ("LevelMPCPlant", include_str!("../../examples/LevelMPCPlant.mo")),
    ("ApcTank", include_str!("../../examples/ApcTank.mo")),
    ("IdentTankTwin", include_str!("../../examples/IdentTankTwin.mo")),
    ("IdentTank", include_str!("../../examples/IdentTank.mo")),
    ("FiltrationStation", include_str!("../../examples/FiltrationStation.mo")),
    ("LevelFlowRig", include_str!("../../examples/LevelFlowRig.mo")),
    ("InvertedPendulum", include_str!("../../examples/InvertedPendulum.mo")),
    ("LevelControlAnalogFilter", include_str!("../../examples/LevelControlAnalogFilter.mo")),
    ("PickAndPlace", include_str!("../../examples/PickAndPlace.mo")),
    ("IndexingStation", include_str!("../../examples/IndexingStation.mo")),
    ("DosingPEA", include_str!("../../examples/DosingPEA.mo")),
    ("PicoLedDimmer", include_str!("../../examples/PicoLedDimmer.mo")),
    ("PicoHotWater", include_str!("../../examples/PicoHotWater.mo")),
    ("PicoLevelControl", include_str!("../../examples/PicoLevelControl.mo")),
    ("PicoRoomTemperature", include_str!("../../examples/PicoRoomTemperature.mo")),
    ("BatchBranches", include_str!("../../examples/BatchBranches.mo")),
    ("DosingRecipe", include_str!("../../examples/DosingRecipe.mo")),
    ("BatchAbort", include_str!("../../examples/BatchAbort.mo")),
    ("PicoBounce", include_str!("../../examples/PicoBounce.mo")),
    ("PicoPwmRc", include_str!("../../examples/PicoPwmRc.mo")),
    ("PicoSolenoid", include_str!("../../examples/PicoSolenoid.mo")),
    ("PicoPull", include_str!("../../examples/PicoPull.mo")),
    ("PicoOpenDrain", include_str!("../../examples/PicoOpenDrain.mo")),
    ("PicoLatency", include_str!("../../examples/PicoLatency.mo")),
    ("StirredTankPEA", include_str!("../../examples/StirredTankPEA.mo")),
    ("LevelLoopPEA", include_str!("../../examples/LevelLoopPEA.mo")),
    ("FillingStationPEA", include_str!("../../examples/FillingStationPEA.mo")),
    ("TransferPEA", include_str!("../../examples/TransferPEA.mo")),
    ("IOLinkTank", include_str!("../../examples/IOLinkTank.mo")),
    ("WorkpieceLine", include_str!("../../examples/WorkpieceLine.mo")),
    ("SortingLine", include_str!("../../examples/SortingLine.mo")),
    ("BottleFilling", include_str!("../../examples/BottleFilling.mo")),
    ("StarWheelTransfer", include_str!("../../examples/StarWheelTransfer.mo")),
    ("StarWheelEntry", include_str!("../../examples/StarWheelEntry.mo")),
    ("FillingTurntable", include_str!("../../examples/FillingTurntable.mo")),
    ("CappingTurntable", include_str!("../../examples/CappingTurntable.mo")),
    ("B1Station", include_str!("../../examples/B1Station.mo")),
    ("MobileRobotTransfer", include_str!("../../examples/MobileRobotTransfer.mo")),
    ("LevelControlMqtt", include_str!("../../examples/LevelControlMqtt.mo")),
    ("LabRigFilling", include_str!("../../examples/LabRigFilling.mo")),
    ("PipeTemperature", include_str!("../../examples/PipeTemperature.mo")),
    ("PicoStepper", include_str!("../../examples/PicoStepper.mo")),
    ("PicoUltrasonic", include_str!("../../examples/PicoUltrasonic.mo")),
    ("PicoBusSensors", include_str!("../../examples/PicoBusSensors.mo")),
    ("PicoPendulumDisplay", include_str!("../../examples/PicoPendulumDisplay.mo")),
    ("PicoGreenhouse", include_str!("../../examples/PicoGreenhouse.mo")),
    ("PicoSevenSegment", include_str!("../../examples/PicoSevenSegment.mo")),
    ("LevelControlRequirements", include_str!("../../examples/LevelControlRequirements.mo")),
    ("DutyStandbyPumps", include_str!("../../examples/DutyStandbyPumps.mo")),
    ("BufferLine", include_str!("../../examples/BufferLine.mo")),
    ("MergingLine", include_str!("../../examples/MergingLine.mo")),
    ("BinLoading", include_str!("../../examples/BinLoading.mo")),
    ("TunnelTraffic", include_str!("../../examples/TunnelTraffic.mo")),
    ("TwoHandPress", include_str!("../../examples/TwoHandPress.mo")),
    ("CarPark", include_str!("../../examples/CarPark.mo")),
    ("RoomTemperatureControl", include_str!("../../examples/RoomTemperatureControl.mo")),
    ("DrainingTank", include_str!("../../examples/DrainingTank.mo")),
    ("DrainingTankAnySetPoint", include_str!("../../examples/DrainingTankAnySetPoint.mo")),
    ("LearnedDrainingTank", include_str!("../../examples/LearnedDrainingTank.mo")),
    ("CarParkSequence", include_str!("../../examples/CarParkSequence.mo")),
    ("DrainingTankLinearMPC", include_str!("../../examples/DrainingTankLinearMPC.mo")),
    ("PicoLedDimmerC", include_str!("../../examples/PicoLedDimmerC.mo")),
    ("PicoWebServer", include_str!("../../examples/PicoWebServer.mo")),
];

/// The files an example needs beside it, (example, file, text) each, written to the folder it
/// opens in: its SPICE blocks' schematics (a block is a schematic of the diagram's folder), its
/// project's settings (a learned controller's training task), its MCU blocks' descriptions and
/// programs (a program in a folder of its own: the other .py files of its folder go onto the chip),
/// its superstate's class (a class of the diagram's folder).
pub const EXAMPLE_FILES: [(&str, &str, &str); 68] = [
    ("SortingLine", "chute.stl", include_str!("../../examples/chute.stl")),
    ("PipeTemperature", "Pipe.mo", include_str!("../../examples/Pipe.mo")),
    ("PipeTemperature", "PipeCell.scad", include_str!("../../examples/PipeCell.scad")),
    ("LevelControlAnalogFilter", "LevelFilter.asc", include_str!("../../examples/LevelFilter.asc")),
    ("InvertedPendulum", "fabelica.json", include_str!("../../examples/fabelica.json")),
    ("LearnedDrainingTank", "fabelica.json", include_str!("../../examples/fabelica.json")),
    ("InvertedPendulum", "InvertedPendulum.scad", include_str!("../../examples/InvertedPendulum.scad")),
    ("PicoLedDimmer", "DimmerPico.mcu.json", include_str!("../../examples/DimmerPico.mcu.json")),
    ("PicoLedDimmer", "dimmer/main.py", include_str!("../../examples/dimmer/main.py")),
    ("PicoHotWater", "HotWaterPico.mcu.json", include_str!("../../examples/HotWaterPico.mcu.json")),
    ("PicoHotWater", "hotwater/main.py", include_str!("../../examples/hotwater/main.py")),
    ("PicoLevelControl", "LevelPico.mcu.json", include_str!("../../examples/LevelPico.mcu.json")),
    ("PicoLevelControl", "level/main.py", include_str!("../../examples/level/main.py")),
    ("PicoRoomTemperature", "RoomPico.mcu.json", include_str!("../../examples/RoomPico.mcu.json")),
    ("PicoRoomTemperature", "room/main.py", include_str!("../../examples/room/main.py")),
    ("BatchAbort", "BatchProduction.mo", include_str!("../../examples/BatchProduction.mo")),
    ("PicoBounce", "BouncePico.mcu.json", include_str!("../../examples/BouncePico.mcu.json")),
    ("PicoBounce", "bounce/main.py", include_str!("../../examples/bounce/main.py")),
    ("PicoPwmRc", "PwmPico.mcu.json", include_str!("../../examples/PwmPico.mcu.json")),
    ("PicoPwmRc", "pwm/main.py", include_str!("../../examples/pwm/main.py")),
    ("PicoSolenoid", "ValvePico.mcu.json", include_str!("../../examples/ValvePico.mcu.json")),
    ("PicoSolenoid", "valves/main.py", include_str!("../../examples/valves/main.py")),
    ("PicoPull", "PullPico.mcu.json", include_str!("../../examples/PullPico.mcu.json")),
    ("PicoPull", "pull/main.py", include_str!("../../examples/pull/main.py")),
    ("PicoOpenDrain", "OpenDrainPico.mcu.json", include_str!("../../examples/OpenDrainPico.mcu.json")),
    ("PicoOpenDrain", "opendrain/main.py", include_str!("../../examples/opendrain/main.py")),
    ("PicoLatency", "LatencyPico.mcu.json", include_str!("../../examples/LatencyPico.mcu.json")),
    ("PicoLatency", "latency/main.py", include_str!("../../examples/latency/main.py")),
    ("B1Station", "B1.mo", include_str!("../../examples/B1.mo")),
    ("B1Station", "Resources/camera.scad", include_str!("../../examples/Resources/camera.scad")),
    ("B1Station", "Resources/filling.scad", include_str!("../../examples/Resources/filling.scad")),
    ("B1Station", "Resources/guides_rest.scad", include_str!("../../examples/Resources/guides_rest.scad")),
    ("B1Station", "Resources/openscad/conveyors/bottle_stopper.scad", include_str!("../../examples/Resources/openscad/conveyors/bottle_stopper.scad")),
    ("B1Station", "Resources/openscad/conveyors/measured.scad", include_str!("../../examples/Resources/openscad/conveyors/measured.scad")),
    ("B1Station", "Resources/openscad/plates/base_plate.scad", include_str!("../../examples/Resources/openscad/plates/base_plate.scad")),
    ("B1Station", "Resources/openscad/plates/corner_brackets.scad", include_str!("../../examples/Resources/openscad/plates/corner_brackets.scad")),
    ("B1Station", "Resources/openscad/plates/fixing_plate_90x30.scad", include_str!("../../examples/Resources/openscad/plates/fixing_plate_90x30.scad")),
    ("B1Station", "Resources/openscad/plates/mounting_plate.scad", include_str!("../../examples/Resources/openscad/plates/mounting_plate.scad")),
    ("B1Station", "Resources/openscad/profiles/measured.scad", include_str!("../../examples/Resources/openscad/profiles/measured.scad")),
    ("B1Station", "Resources/openscad/profiles/measured_sections.scad", include_str!("../../examples/Resources/openscad/profiles/measured_sections.scad")),
    ("B1Station", "Resources/openscad/rotary_table/bottle_guide.scad", include_str!("../../examples/Resources/openscad/rotary_table/bottle_guide.scad")),
    ("B1Station", "Resources/openscad/rotary_table/star_wheels.scad", include_str!("../../examples/Resources/openscad/rotary_table/star_wheels.scad")),
    ("B1Station", "Resources/plate.scad", include_str!("../../examples/Resources/plate.scad")),
    ("B1Station", "Resources/station_parts.scad", include_str!("../../examples/Resources/station_parts.scad")),
    ("PicoStepper", "StepperPico.mcu.json", include_str!("../../examples/StepperPico.mcu.json")),
    ("PicoStepper", "stepper/main.py", include_str!("../../examples/stepper/main.py")),
    ("PicoUltrasonic", "UltrasonicPico.mcu.json", include_str!("../../examples/UltrasonicPico.mcu.json")),
    ("PicoUltrasonic", "ultrasonic/main.py", include_str!("../../examples/ultrasonic/main.py")),
    ("PicoBusSensors", "BusPico.mcu.json", include_str!("../../examples/BusPico.mcu.json")),
    ("PicoBusSensors", "bus/main.py", include_str!("../../examples/bus/main.py")),
    ("PicoBusSensors", "bus/bmp280.py", include_str!("../../examples/bus/bmp280.py")),
    ("PicoBusSensors", "bus/max31865.py", include_str!("../../examples/bus/max31865.py")),
    ("PicoPendulumDisplay", "PendulumPico.mcu.json", include_str!("../../examples/PendulumPico.mcu.json")),
    ("PicoPendulumDisplay", "pendulum/main.py", include_str!("../../examples/pendulum/main.py")),
    ("PicoPendulumDisplay", "pendulum/mpu6050.py", include_str!("../../examples/pendulum/mpu6050.py")),
    ("PicoPendulumDisplay", "pendulum/ssd1306.py", include_str!("../../examples/pendulum/ssd1306.py")),
    ("PicoGreenhouse", "GreenhousePico.mcu.json", include_str!("../../examples/GreenhousePico.mcu.json")),
    ("PicoGreenhouse", "greenhouse/main.py", include_str!("../../examples/greenhouse/main.py")),
    ("PicoGreenhouse", "greenhouse/lcd1602.py", include_str!("../../examples/greenhouse/lcd1602.py")),
    ("PicoSevenSegment", "SevenSegmentPico.mcu.json", include_str!("../../examples/SevenSegmentPico.mcu.json")),
    ("PicoSevenSegment", "sevenseg/main.py", include_str!("../../examples/sevenseg/main.py")),
    ("PicoLedDimmerC", "DimmerCPico.mcu.json", include_str!("../../examples/DimmerCPico.mcu.json")),
    ("PicoLedDimmerC", "dimmer_c/main.c", include_str!("../../examples/dimmer_c/main.c")),
    ("PicoLedDimmerC", "dimmer_c/CMakeLists.txt", include_str!("../../examples/dimmer_c/CMakeLists.txt")),
    ("PicoLedDimmerC", "dimmer_c/pico_sdk_import.cmake", include_str!("../../examples/dimmer_c/pico_sdk_import.cmake")),
    ("PicoLedDimmerC", "dimmer_c/LICENSES.txt", include_str!("../../examples/dimmer_c/LICENSES.txt")),
    ("PicoWebServer", "WebPico.mcu.json", include_str!("../../examples/WebPico.mcu.json")),
    ("PicoWebServer", "web/main.py", include_str!("../../examples/web/main.py")),
];

/// The files an example needs beside it that are no text, as [EXAMPLE_FILES]: its FMU blocks' FMUs, an
/// MCU block's C firmware as built.
pub const EXAMPLE_BLOBS: [(&str, &str, &[u8]); 2] = [
    ("LabRigFilling", "LabRig.fmu", include_bytes!("../../examples/LabRig.fmu")),
    ("PicoLedDimmerC", "dimmer_c/dimmer_c.uf2", include_bytes!("../../examples/dimmer_c/dimmer_c.uf2")),
];

/// Example `name`'s entry in the manual (docs/examples/): its theme's page, its name as the anchor.
pub fn example_page(name: &str) -> Option<String> {
    #[derive(serde::Deserialize)]
    struct Theme {
        page: String,
        examples: Vec<Example>,
    }
    #[derive(serde::Deserialize)]
    struct Example {
        name: String,
    }
    let themes: Vec<Theme> = serde_json::from_str(include_str!("../../examples/index.json")).unwrap_or_default();
    let t = themes.into_iter().find(|t| t.examples.iter().any(|e| e.name == name))?;
    Some(format!("examples/{}.html#{}", t.page.trim_end_matches(".md"), name.to_ascii_lowercase()))
}

/// The examples by theme, in the manual's order (examples/index.json, which docs/examples/ follows):
/// (theme, name, title) each.
pub fn example_index() -> Vec<(String, String, String)> {
    #[derive(serde::Deserialize)]
    struct Theme {
        theme: String,
        examples: Vec<Example>,
    }
    #[derive(serde::Deserialize)]
    struct Example {
        name: String,
        title: String,
    }
    let themes: Vec<Theme> = serde_json::from_str(include_str!("../../examples/index.json")).unwrap_or_default(); // (a test reads it)
    themes.into_iter().flat_map(|t| t.examples.into_iter().map(move |e| (t.theme.clone(), e.name, e.title))).collect()
}
