// How-to "Exchange messages over MQTT": the Coupling dialog with MQTT on, over the example LevelControlMqtt
export default async function (app) {
  await app.example("LevelControlMqtt.mo");
  await app.theme("light");
  app.useS.setState({ coupling: { server: false, client: false, profinet: false, port: 4840, url: "", template: "", mqtt: true, broker: "mqtt://broker.local:1883", mqttUser: "station", statusTopic: "plant/t101/status" }, moMode: "realtime", panel: null, sel: [] });
  await app.settle(1000);
  app.useS.setState({ dialog: { k: "coupling" } });
  await app.settle(2000);
  await app.shot("dialog");
}
