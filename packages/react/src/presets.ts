/**
 * Presets opcionais do SDK-DX v2 §4. Não há estado autoritativo nem rotas RPC
 * neste arquivo: cada controle é uma composição fina dos hooks públicos.
 * `asChild` entrega a raiz ao elemento do dev, mesclando estilo e eventos.
 */
import {
  cloneElement,
  createElement,
  isValidElement,
  useEffect,
  useRef,
  useState,
  type CSSProperties,
  type ReactElement,
  type ReactNode,
} from "react";
import {
  useAudio,
  useBluetooth,
  useBrightness,
  useConnectivity,
  useNightLight,
  useNotifications,
  usePower,
  useSession,
  useTray,
  useWifi,
  useWindows,
} from "./hooks.ts";

export interface PresetProps {
  children?: ReactNode;
  className?: string;
  style?: CSSProperties;
  /** Usa o único elemento filho como raiz, em vez de criar uma `<div>`. */
  asChild?: boolean;
}

type Props = Record<string, unknown>;

function mergeSlotProps(element: ReactElement, props: Props): Props {
  const own = (element.props ?? {}) as Props;
  const merged = { ...props };
  if (props.style || own.style) {
    merged.style = {
      ...((props.style ?? {}) as CSSProperties),
      ...((own.style ?? {}) as CSSProperties),
    };
  }
  if (props.className || own.className) {
    merged.className = [props.className, own.className].filter(Boolean).join(" ");
  }
  for (const [name, value] of Object.entries(props)) {
    const existing = own[name];
    if (/^on[A-Z]/.test(name) && typeof value === "function" && typeof existing === "function") {
      const presetHandler = value as (...args: unknown[]) => void;
      const childHandler = existing as (...args: unknown[]) => void;
      merged[name] = (...args: unknown[]) => {
        childHandler(...args);
        presetHandler(...args);
      };
    }
  }
  return merged;
}

function renderPreset(
  props: PresetProps,
  tag: string,
  rootProps: Props,
  content?: ReactNode,
  replaceChildren = false,
) {
  const { asChild, children } = props;
  if (asChild) {
    if (!isValidElement(children)) {
      throw new Error("asChild exige um único elemento React como filho");
    }
    const merged = mergeSlotProps(children, rootProps);
    return replaceChildren
      ? cloneElement(children, merged, content)
      : cloneElement(children, merged);
  }
  return createElement(tag, rootProps, replaceChildren ? content : children);
}

const floating: CSSProperties = {
  position: "fixed",
  right: 12,
  top: 40,
  display: "flex",
  flexDirection: "column",
  gap: 8,
  minWidth: 240,
  padding: 12,
  borderRadius: 8,
  background: "#181c24f2",
  color: "#dfe3ec",
  font: "13px sans-serif",
  zIndex: 10002,
};

/** Raiz visual de tela cheia; toda a composição interna continua sendo do dev. */
export function Desktop(props: PresetProps) {
  return renderPreset(props, "div", {
    "data-shellkit-desktop": true,
    className: props.className,
    style: {
      position: "fixed",
      inset: 0,
      overflow: "hidden",
      background: "#14161c",
      ...props.style,
    },
  });
}

/** Painel de configurações rápidas construído apenas com hooks públicos. */
export function QuickSettings(props: PresetProps) {
  const connectivity = useConnectivity();
  const wifi = useWifi();
  const bluetooth = useBluetooth();
  const audio = useAudio();
  const power = usePower();
  const nightLight = useNightLight();
  const [wifiListOpen, setWifiListOpen] = useState(false);
  const [wifiBusy, setWifiBusy] = useState<
    "toggle" | "scan" | "connect" | "disconnect" | "forget" | null
  >(null);
  const [wifiError, setWifiError] = useState<string | null>(null);
  const [wifiPassword, setWifiPassword] = useState("");
  const [bluetoothListOpen, setBluetoothListOpen] = useState(false);
  const [bluetoothBusy, setBluetoothBusy] = useState(false);
  const [bluetoothError, setBluetoothError] = useState<string | null>(null);
  const [discoveryTarget, setDiscoveryTarget] = useState<boolean | null>(null);
  const [bluetoothPairingTarget, setBluetoothPairingTarget] = useState<string | null>(null);
  const [bluetoothForgetTarget, setBluetoothForgetTarget] = useState<string | null>(null);
  const [bluetoothPairingResponse, setBluetoothPairingResponse] = useState(false);
  const [powerTarget, setPowerTarget] = useState<string | null>(null);
  const [powerError, setPowerError] = useState<string | null>(null);
  const [audioError, setAudioError] = useState<string | null>(null);
  const [audioListOpen, setAudioListOpen] = useState(false);
  const [audioVolume, setAudioVolume] = useState<number | null>(null);
  const audioVolumeRef = useRef<number | null>(null);
  const audioPendingRef = useRef<number | null>(null);
  const audioDraggingRef = useRef(false);
  useEffect(() => {
    if (discoveryTarget === null) return;
    if (bluetooth.discovering === discoveryTarget) {
      setDiscoveryTarget(null);
      return;
    }
    const timeout = setTimeout(() => {
      setDiscoveryTarget(null);
      setBluetoothError("O BlueZ não confirmou a mudança de descoberta");
    }, 12000);
    return () => clearTimeout(timeout);
  }, [bluetooth.discovering, discoveryTarget]);
  const runBluetooth = (
    action: () => Promise<unknown>,
    onFailure?: () => void,
    onFinally?: () => void,
  ) => {
    setBluetoothBusy(true);
    setBluetoothError(null);
    void action()
      .catch((error: unknown) => {
        setBluetoothError(error instanceof Error ? error.message : String(error));
        onFailure?.();
      })
      .finally(() => {
        setBluetoothBusy(false);
        onFinally?.();
      });
  };
  const toggleBluetooth = () => runBluetooth(() => bluetooth.setPowered(!bluetooth.powered));
  const toggleDiscovery = () => {
    const target = !bluetooth.discovering;
    setBluetoothListOpen(true);
    if (discoveryTarget !== null) return;
    setDiscoveryTarget(target);
    runBluetooth(
      target ? () => bluetooth.startDiscovery() : () => bluetooth.stopDiscovery(),
      () => setDiscoveryTarget(null),
    );
  };
  const pairDevice = (id: string) => {
    setBluetoothPairingTarget(id);
    runBluetooth(
      () => bluetooth.pair(id),
      undefined,
      () => setBluetoothPairingTarget(null),
    );
  };
  const forgetDevice = (id: string) => {
    setBluetoothForgetTarget(id);
    runBluetooth(
      () => bluetooth.forget(id),
      undefined,
      () => setBluetoothForgetTarget(null),
    );
  };
  const respondPairing = (accepted: boolean) => {
    const request = bluetooth.pairing;
    if (!request || bluetoothPairingResponse) return;
    setBluetoothPairingResponse(true);
    setBluetoothError(null);
    void bluetooth
      .pair(request.device, accepted)
      .catch((error: unknown) => {
        setBluetoothError(error instanceof Error ? error.message : String(error));
      })
      .finally(() => setBluetoothPairingResponse(false));
  };
  const choosePowerProfile = (profile: string) => {
    if (powerTarget !== null) return;
    setPowerTarget(profile);
    setPowerError(null);
    void power
      .setProfile(profile)
      .catch((error: unknown) => {
        setPowerError(error instanceof Error ? error.message : String(error));
      })
      .finally(() => setPowerTarget(null));
  };
  const runAudio = (action: () => Promise<unknown>) => {
    setAudioError(null);
    void action().catch((error: unknown) => {
      setAudioError(error instanceof Error ? error.message : String(error));
    });
  };
  const [wifiTarget, setWifiTarget] = useState<boolean | null>(null);
  const [wifiJoining, setWifiJoining] = useState<string | null>(null);
  const [wifiLeaving, setWifiLeaving] = useState(false);
  // `wifiTarget` é apenas uma transição visual: o valor publicado continua
  // sendo o do snapshot autoritativo. A transição termina quando ele confirma.
  useEffect(() => {
    if (wifiTarget === null) return;
    if (wifi.enabled === wifiTarget) {
      setWifiTarget(null);
      return;
    }
    const timeout = setTimeout(() => {
      setWifiTarget(null);
      setWifiError("O NetworkManager não confirmou a mudança do rádio");
    }, 8000);
    return () => clearTimeout(timeout);
  }, [wifi.enabled, wifiTarget]);
  useEffect(() => {
    if (wifiJoining === null) return;
    if (wifi.active === wifiJoining) {
      setWifiJoining(null);
      return;
    }
    const timeout = setTimeout(() => {
      setWifiJoining(null);
      setWifiError("A rede não confirmou conexão no snapshot");
    }, 12000);
    return () => clearTimeout(timeout);
  }, [wifi.active, wifiJoining]);
  useEffect(() => {
    if (!wifiLeaving) return;
    if (wifi.active === null) {
      setWifiLeaving(false);
      return;
    }
    const timeout = setTimeout(() => {
      setWifiLeaving(false);
      setWifiError("A desconexão não foi confirmada no snapshot");
    }, 12000);
    return () => clearTimeout(timeout);
  }, [wifi.active, wifiLeaving]);
  const runWifi = (
    kind: "toggle" | "scan" | "connect" | "disconnect" | "forget",
    action: () => Promise<unknown>,
    onFailure?: () => void,
  ) => {
    setWifiBusy(kind);
    setWifiError(null);
    void action()
      .catch((error: unknown) => {
        setWifiError(error instanceof Error ? error.message : String(error));
        onFailure?.();
      })
      .finally(() => setWifiBusy(null));
  };
  const toggleWifi = () => {
    const target = !wifi.enabled;
    setWifiTarget(target);
    runWifi("toggle", () => wifi.setEnabled(target), () => setWifiTarget(null));
  };
  const scanWifi = () => {
    setWifiListOpen(true);
    runWifi("scan", () => wifi.scan());
  };
  const joinWifi = (ssid: string) => {
    const password = wifiPassword;
    setWifiPassword("");
    setWifiJoining(ssid);
    runWifi(
      "connect",
      () => wifi.connect(ssid, password || undefined),
      () => setWifiJoining(null),
    );
  };
  const leaveWifi = () => {
    setWifiLeaving(true);
    runWifi("disconnect", () => wifi.disconnect(), () => setWifiLeaving(false));
  };
  const forgetWifi = (ssid: string) => {
    runWifi("forget", () => wifi.forget(ssid));
  };
  const outputs = audio.nodes.filter((node) => node.kind === "output");
  const profiles = audio.nodes.filter((node) => node.kind === "profile");
  // Card profiles describe every connected port GNOME shows. Plain ALSA sinks
  // are the same choices under raw names, so hide them when profiles exist.
  const outputChoices = profiles.length > 0
    ? [...profiles, ...outputs.filter((node) => !node.id.startsWith("output:alsa_output."))]
    : outputs;
  const output =
    outputs.find((node) => node.default) ?? outputs[0] ?? null;
  const cardKey = (id: string) => id.split(":")[1]?.replace(/^alsa_card\./, "") ?? "";
  const activeProfile =
    profiles.find(
      (node) =>
        node.default && output && output.id.includes(cardKey(node.id)),
    ) ??
    profiles.find((node) => node.default) ??
    null;
  const selectedChoice =
    activeProfile ??
    outputChoices.find((node) => node.default) ??
    outputChoices[0] ??
    null;
  useEffect(() => {
    if (!output) {
      setAudioVolume(null);
      audioVolumeRef.current = null;
      return;
    }
    // Enquanto o ponteiro está no slider, a releitura do RPC não pode
    // sobrescrever o valor local — era isso que fazia o painel tremer.
    if (audioDraggingRef.current) return;
    setAudioVolume(output.volume);
    audioVolumeRef.current = output.volume;
  }, [output?.id, output?.volume]);
  const changeAudioVolume = (value: number) => {
    audioDraggingRef.current = true;
    audioVolumeRef.current = value;
    audioPendingRef.current = value;
    setAudioVolume(value);
  };
  const commitAudioVolume = () => {
    audioDraggingRef.current = false;
    const value = audioPendingRef.current;
    audioPendingRef.current = null;
    if (value === null || !output) return;
    if (Math.abs(value - output.volume) < 0.000_5) return;
    runAudio(() => audio.setVolume(output.id, value));
  };
  const batteryPercent = power.battery?.percent ?? null;
  const powerProfileLabel = (profile: string) =>
    profile === "power-saver"
      ? "Economia"
      : profile === "balanced"
        ? "Equilibrado"
        : profile === "performance"
          ? "Desempenho"
          : profile;
  const pairingRequest = bluetooth.pairing;
  const pairingName = pairingRequest
    ? (bluetooth.devices.find((device) => device.id === pairingRequest.device)?.name ??
      pairingRequest.device)
    : null;
  const content = [
    createElement(
      "span",
      { key: "connectivity" },
      connectivity.online ? `online · ${connectivity.type ?? "rede"}` : "offline",
    ),
    wifi.present
      ? createElement(
          "button",
          {
            key: "wifi",
            "data-shellkit-wifi-enabled": String(wifi.enabled),
            "data-shellkit-wifi-transition": wifiTarget === null ? "" : String(wifiTarget),
            "aria-pressed": wifi.enabled,
            disabled:
              wifiBusy !== null ||
              wifiTarget !== null ||
              wifiJoining !== null ||
              wifiLeaving,
            onClick: toggleWifi,
          },
          wifiTarget !== null
            ? wifiTarget
              ? "Ligando Wi-Fi…"
              : "Desligando Wi-Fi…"
            : `Wi-Fi ${wifi.enabled ? "ligado" : "desligado"}`,
        )
      : null,
    wifi.present
      ? createElement(
          "button",
          {
            key: "wifi-scan",
            "data-shellkit-wifi-scan": true,
            disabled:
              !wifi.enabled ||
              wifiBusy !== null ||
              wifiTarget !== null ||
              wifiJoining !== null ||
              wifiLeaving,
            onClick: scanWifi,
          },
          wifiBusy === "scan" ? "Buscando…" : "Buscar redes",
        )
      : null,
    bluetooth.supported
      ? createElement(
          "button",
          {
            key: "bluetooth",
            "data-shellkit-bluetooth-powered": true,
            disabled: bluetoothBusy,
            onClick: toggleBluetooth,
          },
          `Bluetooth ${bluetooth.powered ? "ligado" : "desligado"}`,
        )
      : null,
    bluetooth.supported
      ? createElement(
          "button",
          {
            key: "bluetooth-discovery",
            "data-shellkit-bluetooth-discovery": true,
            "data-shellkit-bluetooth-discovering": discoveryTarget ?? bluetooth.discovering,
            disabled: bluetoothBusy || discoveryTarget !== null,
            onClick: toggleDiscovery,
          },
          discoveryTarget === true
            ? "Buscando dispositivos…"
            : discoveryTarget === false
              ? "Parando descoberta…"
              : bluetooth.discovering
                ? "Parar descoberta"
                : "Buscar dispositivos",
        )
      : null,
    bluetooth.supported
      ? createElement(
          "section",
          {
            key: "bluetooth-devices",
            hidden: !bluetoothListOpen,
            "data-shellkit-bluetooth-devices": true,
            style: {
              display: bluetoothListOpen ? "flex" : "none",
              flexDirection: "column",
              gap: 4,
            },
          },
          createElement(
            "strong",
            { key: "title" },
            discoveryTarget === true || bluetooth.discovering
              ? "Buscando dispositivos…"
              : "Dispositivos Bluetooth",
          ),
          bluetooth.devices.length === 0
            ? createElement(
                "span",
                { key: "empty" },
                discoveryTarget === true || bluetooth.discovering
                  ? "Buscando dispositivos…"
                  : "Nenhum dispositivo conhecido",
              )
            : createElement(
                "ul",
                { key: "list", style: { margin: 0, paddingLeft: 18 } },
                bluetooth.devices.map((device) =>
                  createElement(
                    "li",
                    {
                      key: device.id,
                      "data-shellkit-bluetooth-device": device.id,
                    },
                    createElement(
                      "span",
                      { key: "name" },
                      `${device.name} · ${device.paired ? "pareado" : "não pareado"}${
                        device.connected ? " · conectado" : ""
                      }${device.battery !== null ? ` · ${device.battery}%` : ""}`,
                    ),
                    device.paired
                      ? createElement(
                          "button",
                          {
                            key: "forget",
                            "data-shellkit-bluetooth-forget": device.id,
                            disabled: bluetoothBusy,
                            onClick: () => forgetDevice(device.id),
                          },
                          bluetoothForgetTarget === device.id ? "Despareando…" : "Desparear",
                        )
                      : createElement(
                          "button",
                          {
                            key: "pair",
                            "data-shellkit-bluetooth-pair": device.id,
                            disabled: bluetoothBusy,
                            onClick: () => pairDevice(device.id),
                          },
                          bluetoothPairingTarget === device.id ? "Pareando…" : "Parear",
                        ),
                  ),
                ),
              ),
          pairingRequest
            ? createElement(
                "div",
                {
                  key: "pairing-request",
                  role: "dialog",
                  "data-shellkit-bluetooth-pairing": pairingRequest.device,
                },
                createElement(
                  "strong",
                  { key: "question" },
                  pairingRequest.response_required
                    ? pairingRequest.passkey
                      ? `Confirme o código ${pairingRequest.passkey} para ${pairingName}`
                      : `Autorizar pareamento com ${pairingName}?`
                    : `Digite o código ${pairingRequest.passkey ?? "solicitado"} em ${pairingName}`,
                ),
                pairingRequest.response_required
                  ? createElement(
                      "div",
                      { key: "answers" },
                      createElement(
                        "button",
                        {
                          "data-shellkit-bluetooth-pair-confirm": true,
                          disabled: bluetoothPairingResponse,
                          onClick: () => respondPairing(true),
                        },
                        "Confirmar",
                      ),
                      createElement(
                        "button",
                        {
                          "data-shellkit-bluetooth-pair-cancel": true,
                          disabled: bluetoothPairingResponse,
                          onClick: () => respondPairing(false),
                        },
                        "Cancelar",
                      ),
                    )
                  : null,
              )
            : null,
        )
      : null,
    bluetoothError
      ? createElement(
          "span",
          { key: "bluetooth-error", role: "alert", "data-shellkit-bluetooth-error": true },
          bluetoothError,
        )
      : null,
    output
      ? createElement(
          "section",
          {
            key: "audio",
            "data-shellkit-audio": true,
            style: { display: "flex", flexDirection: "column", gap: 6 },
          },
          outputChoices.length > 1
            ? createElement(
                "div",
                { key: "output-picker" },
                createElement(
                  "button",
                  {
                    key: "output-toggle",
                    "aria-label": "Escolher saída de áudio",
                    "aria-expanded": audioListOpen,
                    "data-shellkit-audio-output-toggle": true,
                    onClick: () => setAudioListOpen((open) => !open),
                  },
                  `Saída: ${selectedChoice?.name ?? output.name}`,
                ),
                createElement(
                  "div",
                  {
                    key: "output-list",
                    hidden: !audioListOpen,
                    "data-shellkit-audio-output-list": true,
                    style: {
                      display: audioListOpen ? "flex" : "none",
                      flexDirection: "column",
                      gap: 4,
                    },
                  },
                  ...outputChoices.map((node) =>
                    createElement(
                      "button",
                      {
                        key: node.id,
                        "aria-pressed": node.id === selectedChoice?.id,
                        "data-shellkit-audio-output-option": node.id,
                        onClick: () => {
                          setAudioListOpen(false);
                          runAudio(() => audio.setDefaultOutput(node.id));
                        },
                        style: {
                          maxWidth: "100%",
                          overflow: "hidden",
                          textOverflow: "ellipsis",
                          whiteSpace: "nowrap",
                        },
                      },
                      `${node.id === selectedChoice?.id ? "✓ " : ""}${node.name}`,
                    ),
                  ),
                ),
              )
            : createElement("strong", { key: "output-name" }, output.name),
          createElement(
            "label",
            { key: "volume", style: { display: "flex", gap: 8, alignItems: "center" } },
            createElement(
              "span",
              { key: "volume-label", style: { minWidth: 52, fontVariantNumeric: "tabular-nums" } },
              `Volume ${Math.round((audioVolume ?? output.volume) * 100)}%`,
            ),
            createElement("input", {
              "aria-label": "Volume",
              "data-shellkit-audio-volume": true,
              "data-shellkit-audio-volume-commit": true,
              type: "range",
              min: 0,
              max: 1,
              step: 0.01,
              value: audioVolume ?? output.volume,
              onChange: (event: { target: { value: string } }) =>
                changeAudioVolume(Number(event.target.value)),
              onPointerUp: commitAudioVolume,
              onPointerCancel: commitAudioVolume,
              onKeyUp: commitAudioVolume,
              onBlur: commitAudioVolume,
            }),
          ),
          createElement(
            "button",
            {
              key: "mute",
              "aria-pressed": output.muted,
              "data-shellkit-audio-mute": true,
              onClick: () => runAudio(() => audio.mute(output.id, !output.muted)),
            },
            output.muted ? "Som ligado" : "Mudo",
          ),
        )
      : null,
    audioError
      ? createElement(
          "span",
          { key: "audio-error", role: "alert", "data-shellkit-audio-error": true },
          audioError,
        )
      : null,
    nightLight.supported
      ? createElement(
          "button",
          {
            key: "night-light",
            onClick: () =>
              void nightLight.set({
                enabled: !nightLight.enabled,
                temperature: nightLight.temperature ?? 4000,
              }),
          },
          `Night light ${nightLight.enabled ? "ligado" : "desligado"}`,
        )
      : null,
    wifi.present
      ? createElement(
          "section",
          {
            key: "wifi-networks",
            hidden: !wifiListOpen,
            "data-shellkit-wifi-networks": true,
            style: {
              display: wifiListOpen ? "flex" : "none",
              flexDirection: "column",
              gap: 4,
            },
          },
          createElement("strong", { key: "title" }, "Redes Wi-Fi"),
          createElement("input", {
            key: "password",
            type: "password",
            "data-shellkit-wifi-password": true,
            "aria-label": "Senha da rede Wi-Fi",
            placeholder: "Senha da rede",
            value: wifiPassword,
            disabled: wifiBusy !== null || wifiTarget !== null,
            onChange: (event: { target: { value: string } }) =>
              setWifiPassword(event.target.value),
          }),
          wifi.active
            ? createElement(
                "button",
                {
                  key: "disconnect",
                  "data-shellkit-wifi-disconnect": true,
                  disabled:
                    wifiBusy !== null ||
                    wifiTarget !== null ||
                    wifiJoining !== null ||
                    wifiLeaving,
                  onClick: leaveWifi,
                },
                wifiLeaving ? "Desconectando…" : `Desconectar ${wifi.active}`,
              )
            : null,
          wifi.networks.length === 0
            ? createElement(
                "span",
                { key: "empty" },
                wifiBusy === "scan" || wifiTarget !== null
                  ? "Atualizando redes…"
                  : "Nenhuma rede visível",
              )
            : createElement(
                "ul",
                { key: "list", style: { margin: 0, paddingLeft: 18 } },
                wifi.networks.map((network, index) =>
                  createElement(
                    "li",
                    {
                      key: `${network.ssid}-${index}`,
                      "data-shellkit-wifi-network": network.ssid,
                      style: { display: "flex", gap: 8, alignItems: "center" },
                    },
                    createElement(
                      "span",
                      { key: "name" },
                      `${network.ssid} · ${network.signal}%${network.active ? " · ativa" : ""}${
                        network.security && network.security !== "open" ? " · protegida" : ""
                      }`,
                    ),
                    network.active
                      ? null
                      : createElement(
                          "button",
                          {
                            key: "connect",
                            "data-shellkit-wifi-connect": network.ssid,
                            disabled:
                              wifiBusy !== null ||
                              wifiTarget !== null ||
                              wifiJoining !== null ||
                              wifiLeaving,
                            onClick: () => joinWifi(network.ssid),
                          },
                          wifiJoining === network.ssid ? "Conectando…" : "Conectar",
                        ),
                  ),
                ),
              ),
          wifi.saved.length > 0
            ? createElement(
                "section",
                { key: "saved", "data-shellkit-wifi-saved": true },
                createElement("strong", { key: "title" }, "Redes salvas"),
                createElement(
                  "ul",
                  { key: "list", style: { margin: 0, paddingLeft: 18 } },
                  wifi.saved.map((ssid) =>
                    createElement(
                      "li",
                      { key: ssid, "data-shellkit-wifi-saved-ssid": ssid },
                      createElement("span", { key: "name" }, ssid),
                      createElement(
                        "button",
                        {
                          key: "forget",
                          "data-shellkit-wifi-forget": ssid,
                          disabled: wifiBusy !== null,
                          onClick: () => forgetWifi(ssid),
                        },
                        wifiBusy === "forget" ? "Esquecendo…" : "Esquecer",
                      ),
                    ),
                  ),
                ),
              )
            : null,
        )
      : null,
    wifiError
      ? createElement(
          "span",
          { key: "wifi-error", role: "alert", "data-shellkit-wifi-error": true },
          wifiError,
        )
      : null,
    power.profiles.length > 0
      ? createElement(
          "section",
          { key: "power-profiles", "data-shellkit-power-profiles": true },
          createElement("strong", { key: "title" }, "Perfil de energia"),
          createElement(
            "div",
            { key: "options", style: { display: "flex", gap: 4, flexWrap: "wrap" } },
            power.profiles.map((profile) => {
              const active = power.profile === profile;
              return createElement(
                "button",
                {
                  key: profile,
                  "data-shellkit-power-profile": profile,
                  "data-shellkit-power-active": active,
                  "aria-pressed": active,
                  disabled: powerTarget !== null,
                  onClick: () => choosePowerProfile(profile),
                  style: {
                    background: active ? "#2563eb" : "#e5e7eb",
                    color: active ? "#ffffff" : "#111827",
                    border: active ? "1px solid #93c5fd" : "1px solid transparent",
                    fontWeight: active ? 700 : 400,
                  },
                },
                powerTarget === profile
                  ? "Aplicando…"
                  : `${active ? "✓ " : ""}${powerProfileLabel(profile)}`,
              );
            }),
          ),
        )
      : null,
    powerError
      ? createElement(
          "span",
          { key: "power-error", role: "alert", "data-shellkit-power-error": true },
          powerError,
        )
      : null,
    power.hasBattery && batteryPercent !== null
      ? createElement("span", { key: "battery" }, `Bateria ${batteryPercent}%`)
      : null,
  ];
  return renderPreset(
    props,
    "section",
    {
      "data-shellkit-quick-settings": true,
      className: props.className,
      style: { ...floating, ...props.style },
    },
    content,
    true,
  );
}

/** Central de notificações; dismiss/invoke/clear/setDnd são os mesmos do hook. */
export function NotificationCenter(props: PresetProps) {
  const notifications = useNotifications();
  const content = [
    createElement(
      "div",
      { key: "header", style: { display: "flex", gap: 8 } },
      createElement("strong", { style: { flex: 1 } }, "Notificações"),
      createElement(
        "button",
        {
          "data-shellkit-notification-dnd-toggle": true,
          onClick: () => void notifications.setDnd(!notifications.dnd),
        },
        notifications.dnd ? "Permitir" : "Não perturbe",
      ),
      createElement(
        "button",
        {
          "data-shellkit-notification-clear": true,
          onClick: () => void notifications.clear(),
        },
        "Limpar",
      ),
    ),
    notifications.list.length === 0
      ? createElement("span", { key: "empty" }, "Nenhuma notificação")
      : notifications.list.map((notification) =>
          createElement(
            "article",
            {
              key: notification.id,
              "data-shellkit-notification-id": notification.id,
            },
            createElement("small", null, notification.app_name),
            createElement("div", null, createElement("strong", null, notification.title)),
            createElement("p", { style: { margin: "4px 0" } }, notification.body),
            notification.actions.map((action) =>
              createElement(
                "button",
                {
                  key: action.id,
                  "data-shellkit-notification-action": action.id,
                  onClick: () => void notifications.invoke(notification.id, action.id),
                },
                action.label,
              ),
            ),
            createElement(
              "button",
              {
                "data-shellkit-notification-dismiss": true,
                onClick: () => void notifications.dismiss(notification.id),
              },
              "Dispensar",
            ),
          ),
        ),
  ];
  return renderPreset(
    props,
    "section",
    {
      "data-shellkit-notification-center": true,
      "data-shellkit-notification-status": notifications.status,
      "data-shellkit-notification-dnd": String(notifications.dnd),
      className: props.className,
      style: { ...floating, ...props.style },
    },
    content,
    true,
  );
}

/** Tray com ativação e entradas de menu expostas pelo hook homônimo. */
export function Tray(props: PresetProps) {
  const tray = useTray();
  const content = tray.items.map((item) =>
    createElement(
      "span",
      { key: item.id, style: { display: "inline-flex", gap: 2 } },
      createElement(
        "button",
        {
          title: item.title,
          onClick: () => void tray.activate(item.id),
          onContextMenu: (event: { preventDefault: () => void }) => {
            event.preventDefault();
            void tray.secondaryActivate(item.id);
          },
        },
        item.title,
      ),
      item.menu.map((entry) =>
        createElement(
          "button",
          {
            key: entry.id,
            disabled: !entry.enabled,
            onClick: () => void tray.triggerMenu(item.id, entry.id),
          },
          entry.label,
        ),
      ),
    ),
  );
  return renderPreset(
    props,
    "div",
    {
      "data-shellkit-tray": true,
      className: props.className,
      style: { display: "flex", gap: 4, alignItems: "center", ...props.style },
    },
    content,
    true,
  );
}

/** Seletor de janelas; foco continua sendo `useWindows().focus`. */
export function AltTab(props: PresetProps) {
  const windows = useWindows();
  const content = windows.windows
    .filter((window) => !window.minimized)
    .map((window) =>
      createElement(
        "button",
        {
          key: window.id,
          "aria-current": window.focused ? "true" : undefined,
          onClick: () => void windows.focus(window.id),
        },
        window.title ?? window.appId ?? window.id,
      ),
    );
  return renderPreset(
    props,
    "nav",
    {
      "data-shellkit-alt-tab": true,
      "aria-label": "Alternar janelas",
      className: props.className,
      style: { ...floating, left: "50%", right: "auto", transform: "translateX(-50%)", ...props.style },
    },
    content,
    true,
  );
}

export interface LockScreenProps extends PresetProps {
  onUnlocked?: () => void;
}

/** Tela de lock/greeter; a senha só é enviada a `session.unlock`, nunca logada. */
export function LockScreen(props: LockScreenProps) {
  const session = useSession();
  const [password, setPassword] = useState("");
  const [error, setError] = useState<string | null>(null);
  if (session.state !== "locked" && session.state !== "greeter") return null;
  const content = createElement(
    "form",
    {
      style: { display: "flex", flexDirection: "column", gap: 8 },
      onSubmit: (event: { preventDefault: () => void }) => {
        event.preventDefault();
        setError(null);
        void session
          .unlock(password)
          .then(() => {
            setPassword("");
            props.onUnlocked?.();
          })
          .catch((reason: unknown) => {
            setPassword("");
            setError(reason instanceof Error ? reason.message : String(reason));
          });
      },
    },
    createElement("strong", null, session.user?.real_name ?? session.user?.name ?? "Desbloquear"),
    createElement("input", {
      "aria-label": "Senha",
      type: "password",
      autoComplete: "current-password",
      value: password,
      onChange: (event: { target: { value: string } }) => setPassword(event.target.value),
    }),
    createElement("button", { type: "submit" }, "Desbloquear"),
    error ? createElement("span", { role: "alert" }, error) : null,
  );
  return renderPreset(
    props,
    "section",
    {
      "data-shellkit-lock-screen": true,
      className: props.className,
      style: {
        position: "fixed",
        inset: 0,
        display: "grid",
        placeItems: "center",
        background: "#10131a",
        color: "#dfe3ec",
        font: "14px sans-serif",
        zIndex: 20000,
        ...props.style,
      },
    },
    content,
    true,
  );
}

export interface OsdProps extends PresetProps {
  message?: ReactNode;
}

/** OSD sem timer próprio: o dev decide quando montá-lo e o que anunciar. */
export function OSD(props: OsdProps) {
  const audio = useAudio();
  const brightness = useBrightness();
  const output =
    audio.nodes.find((node) => node.kind === "output" && node.default) ??
    audio.nodes.find((node) => node.kind === "output") ??
    null;
  if (props.message == null && !output && !brightness.supported) return null;
  const content =
    props.message ??
    (output
      ? `Volume ${Math.round(output.volume * 100)}%`
      : `Brilho ${Math.round((brightness.value ?? 0) * 100)}%`);
  return renderPreset(
    props,
    "div",
    {
      "data-shellkit-osd": true,
      role: "status",
      className: props.className,
      style: {
        position: "fixed",
        left: "50%",
        bottom: 72,
        transform: "translateX(-50%)",
        padding: "10px 16px",
        borderRadius: 8,
        background: "#181c24ee",
        color: "#dfe3ec",
        font: "14px sans-serif",
        zIndex: 10003,
        ...props.style,
      },
    },
    content,
    true,
  );
}
