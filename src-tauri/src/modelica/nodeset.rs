//! The PEA as a device in its PLC's OPC UA information model, after VDI/VDE/NAMUR 2658-5.1 (2022-10, a
//! draft): the server of a PEA shows it in DeviceSet as an instance of a type derived from the abstract
//! PeaDeviceType (its Table 16, built on the OPC UA DI model, OPC 10000-100), its variables the PEA
//! Information Label's (sheet 1).
//!
//! Here that type model and the PEA's own type, as NodeSet2 files: a PLC's development environment that
//! imports information models makes IEC types of them and an instance of the PEA's type. And the program
//! that fills that instance from the frame's PeaInformationLabel, once a cycle. The MTP's nodes stay the
//! frame's, their ids known at export; this is the type plate a POL or an asset tool finds by the DI model.
//!
//! The sheet gives its NodeIds in a digital appendix (VDI2658-5.1.csv), not at hand: the numbers here are
//! this file's own. Its namespace as its Table 30 and its address space have it (12.7.4 writes another).

/// The sheet's namespace.
pub const VDI: &str = "http://www.VDI.de/2658-5-1/UA";
/// Its type model's file.
pub const VDI_FILE: &str = "VDI2658-5-1.NodeSet2.xml";
/// The base and DI models it needs, the oldest it takes: those a development environment of 2020 has.
const UA_REQ: &str = r#"<RequiredModel ModelUri="http://opcfoundation.org/UA/" Version="1.04.7" PublicationDate="2020-07-15T00:00:00Z" />"#;
const DI_REQ: &str = r#"<RequiredModel ModelUri="http://opcfoundation.org/UA/DI/" Version="1.02.2" PublicationDate="2020-06-02T00:00:00Z" />"#;
const DI: &str = "http://opcfoundation.org/UA/DI/";
/// The version and date of the models written here.
const VERSION: &str = r#"Version="1.0.0" PublicationDate="2026-12-07T00:00:00Z""#;
/// The information model object of the PLC's project that holds the PEA's instance, `<PEA>_Device`.
pub const HOLDER: &str = "OPC_UA_Symbols";

/// A type plate variable's OPC UA type.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Text,
    Str,
    Int,
    Health,
}

/// Table 16's variables, the PEA Information Label's: their names the DI interfaces' (IVendorNameplateType,
/// ITagNameplateType, IDeviceHealthType), all mandatory but [OPTIONAL].
const PLATE: [(&str, Kind); 15] = [
    ("AssetId", Kind::Str), ("ComponentName", Kind::Text), ("DeviceClass", Kind::Str), ("DeviceHealth", Kind::Health),
    ("DeviceManual", Kind::Str), ("DeviceRevision", Kind::Str), ("HardwareRevision", Kind::Str), ("Manufacturer", Kind::Text),
    ("ManufacturerUri", Kind::Str), ("Model", Kind::Text), ("ProductCode", Kind::Str), ("ProductInstanceUri", Kind::Str),
    ("RevisionCounter", Kind::Int), ("SerialNumber", Kind::Str), ("SoftwareRevision", Kind::Str),
];

/// The one optional (Table 16: "modelled in the MTP as a static attribute", which it is): a PLC's
/// environment makes an IEC member of it only where asked, so the type plate's program leaves it out.
const OPTIONAL: &str = "DeviceManual";

/// The PEA's own namespace.
pub fn uri(pea: &str) -> String {
    format!("urn:fabelica:pea:{pea}")
}

/// The PEA's type: its name the PEA's, `Type` after it.
pub fn type_name(pea: &str) -> String {
    format!("{pea}Type")
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// A NodeSet2's head: its namespaces (the first its own model's), its model and what it needs, the
/// aliases its nodes use.
fn head(uris: &[&str], reqs: &[&str]) -> String {
    let aliases = [("Int32", "i=6"), ("String", "i=12"), ("LocalizedText", "i=21"), ("HasModellingRule", "i=37"), ("HasTypeDefinition", "i=40"),
        ("HasSubtype", "i=45"), ("HasProperty", "i=46"), ("HasComponent", "i=47"), ("HasInterface", "i=17603")];
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<UANodeSet xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xmlns:xsd=\"http://www.w3.org/2001/XMLSchema\" xmlns=\"http://opcfoundation.org/UA/2011/03/UANodeSet.xsd\">\n  <NamespaceUris>\n{}  </NamespaceUris>\n  <Models>\n    <Model ModelUri=\"{}\" {VERSION}>\n{}    </Model>\n  </Models>\n  <Aliases>\n{}  </Aliases>\n",
        uris.iter().map(|u| format!("    <Uri>{}</Uri>\n", esc(u))).collect::<String>(),
        esc(uris[0]),
        reqs.iter().map(|r| format!("      {r}\n")).collect::<String>(),
        aliases.iter().map(|(a, i)| format!("    <Alias Alias=\"{a}\">{i}</Alias>\n")).collect::<String>()
    )
}

/// VDI/VDE/NAMUR 2658-5.1's PeaDeviceType (Table 16): abstract, a DI TopologyElementType with the DI
/// interfaces of a device's health and its vendor's and its tag's name plates, their variables, and the
/// folder CommunicationSet. (Its optional network addresses, 12.4's connection points, not.)
pub fn vdi() -> String {
    // (ns=1 the sheet's, ns=2 DI)
    let t = "ns=1;i=1001";
    let mut x = head(&[VDI, DI], &[UA_REQ, DI_REQ]);
    x += &format!("  <UAObjectType NodeId=\"{t}\" BrowseName=\"1:PeaDeviceType\" IsAbstract=\"true\">\n    <DisplayName>PeaDeviceType</DisplayName>\n    <Description>A PEA as a device (VDI/VDE/NAMUR 2658-5.1, Table 16): its PEA Information Label (2658-1)</Description>\n    <References>\n      <Reference ReferenceType=\"HasSubtype\" IsForward=\"false\">ns=2;i=1001</Reference>\n      <Reference ReferenceType=\"HasInterface\">ns=2;i=15051</Reference>\n      <Reference ReferenceType=\"HasInterface\">ns=2;i=15035</Reference>\n      <Reference ReferenceType=\"HasInterface\">ns=2;i=15048</Reference>\n    </References>\n  </UAObjectType>\n");
    for (k, (name, kind)) in PLATE.iter().enumerate() {
        // (DeviceHealth a component of the DI enumeration's type, the others properties)
        let (dt, typedef, rel) = match kind {
            Kind::Text => ("LocalizedText", "i=68", "HasProperty"),
            Kind::Str => ("String", "i=68", "HasProperty"),
            Kind::Int => ("Int32", "i=68", "HasProperty"),
            Kind::Health => ("ns=2;i=6244", "i=63", "HasComponent"),
        };
        let rule = if *name == OPTIONAL { "i=80" } else { "i=78" };
        x += &format!("  <UAVariable NodeId=\"ns=1;i={}\" BrowseName=\"2:{name}\" ParentNodeId=\"{t}\" DataType=\"{dt}\">\n    <DisplayName>{name}</DisplayName>\n    <References>\n      <Reference ReferenceType=\"HasTypeDefinition\">{typedef}</Reference>\n      <Reference ReferenceType=\"HasModellingRule\">{rule}</Reference>\n      <Reference ReferenceType=\"{rel}\" IsForward=\"false\">{t}</Reference>\n    </References>\n  </UAVariable>\n", 1100 + k);
    }
    x += &format!("  <UAObject NodeId=\"ns=1;i=1120\" BrowseName=\"1:CommunicationSet\" ParentNodeId=\"{t}\">\n    <DisplayName>CommunicationSet</DisplayName>\n    <References>\n      <Reference ReferenceType=\"HasTypeDefinition\">i=61</Reference>\n      <Reference ReferenceType=\"HasModellingRule\">i=78</Reference>\n      <Reference ReferenceType=\"HasComponent\" IsForward=\"false\">{t}</Reference>\n    </References>\n  </UAObject>\n");
    x + "</UANodeSet>\n"
}

/// The PEA's own type, `<PEA>Type`, derived from PeaDeviceType as the sheet asks (that one is abstract):
/// its namespace the PEA's.
pub fn pea(name: &str) -> String {
    // (ns=1 the PEA's, ns=2 the sheet's, ns=3 DI)
    let vdi_req = format!("<RequiredModel ModelUri=\"{VDI}\" {VERSION} />");
    let mut x = head(&[&uri(name), VDI, DI], &[UA_REQ, DI_REQ, &vdi_req]);
    let t = type_name(name);
    x += &format!("  <UAObjectType NodeId=\"ns=1;i=1001\" BrowseName=\"1:{}\">\n    <DisplayName>{}</DisplayName>\n    <Description>The process equipment assembly {} as a device (VDI/VDE/NAMUR 2658-5.1)</Description>\n    <References>\n      <Reference ReferenceType=\"HasSubtype\" IsForward=\"false\">ns=2;i=1001</Reference>\n    </References>\n  </UAObjectType>\n", esc(&t), esc(&t), esc(name));
    x + "</UANodeSet>\n"
}

/// The program `<PEA>_PeaDevice`, in Structured Text: once a cycle, the type plate of the instance
/// `<PEA>_Device` in the information model object [HOLDER] from the frame's PeaInformationLabel `info`
/// (the frame program `frame`). The IEC type the development environment makes of the PEA's type keeps
/// its variables to itself: they are set through their addresses. A text points at the frame's field
/// (no copy); DeviceHealth NORMAL while the frame's worst quality code is good (16#FF), else FAILURE.
pub fn device_st(pea: &str, frame: &str, info: &str) -> String {
    let at = format!("{HOLDER}.{pea}_Device");
    let from = format!("{frame}.{info}");
    let mut body = String::new();
    for (name, kind) in PLATE.into_iter().filter(|(n, _)| *n != OPTIONAL) {
        body += &match kind {
            Kind::Str => format!("pString := ADR({at}.{name});\npString^ := {from}.{name};\n"),
            Kind::Text => format!("pText := ADR({at}.{name});\npText^.Text.strContent := ADR({from}.{name});\npText^.Text.uLength := INT_TO_UDINT(LEN({from}.{name}));\n"),
            Kind::Int => format!("pNumber := ADR({at}.{name});\npNumber^ := INT_TO_DINT({from}.{name});\n"),
            // ponytail: good or not; VDI/VDE/NAMUR 2658-10 maps the quality codes to the DI states
            Kind::Health => format!("pHealth := ADR({at}.{name});\nIF {from}.{name} = 16#FF THEN\n    pHealth^ := DeviceHealthEnumeration.NORMAL;\nELSE\n    pHealth^ := DeviceHealthEnumeration.FAILURE;\nEND_IF;\n"),
        };
    }
    format!("PROGRAM {pea}_PeaDevice\nVAR\n    pText : POINTER TO OpcUa_LocalizedText;\n    pString : POINTER TO STRING;\n    pNumber : POINTER TO DINT;\n    pHealth : POINTER TO DeviceHealthEnumeration;\nEND_VAR\n{body}END_PROGRAM\n")
}

/// What [device_st] is, for its file's head.
pub fn device_doc(pea: &str, frame: &str) -> String {
    format!("The type plate of the PEA {pea} in the PLC's OPC UA information model (VDI/VDE/NAMUR 2658-5.1): the instance {pea}_Device of {} in the information model object {HOLDER}, from {frame}'s PeaInformationLabel. Call it from {frame}'s task. Generated by fabelica", type_name(pea))
}

/// The PLCopen notes' section on [device_st]'s file: what to do before its import.
pub fn notes(pea: &str) -> String {
    format!("The type plate in the PLC's information model (VDI/VDE/NAMUR 2658-5.1), if wanted
   {pea}_PeaDevice.xml holds the program {pea}_PeaDevice. It shows the PEA as a device in the PLC's
   OPC UA server (an instance of its type in DeviceSet), its type plate the frame's
   PeaInformationLabel. It needs the PEA's information model in the project first, where the PLC's
   development environment imports OPC UA information models (NodeSet2):
   - install the NodeSets the MTP export wrote beside the MTP: {vdi} first, then
     {pea}.NodeSet2.xml (they need the OPC UA base and DI models, which such an environment brings);
   - add an information model of {uri} to the application, named {holder}; take {ty} into it
     and let the environment generate its IEC declarations;
   - make an instance of {ty} named {pea}_Device, its place DeviceSet;
   - import {pea}_PeaDevice.xml and add the program to the frame's task, after the frame.
   The MTP's nodes stay the frame's: nothing changes in the MTP.

", vdi = VDI_FILE, uri = uri(pea), holder = HOLDER, ty = type_name(pea))
}
