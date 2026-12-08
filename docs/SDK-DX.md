# SDK-DX v2 — capacidades primeiro, componentes opcionais

Complementa SPEC 7.1–7.4. O contrato é o **catálogo de capacidades** (§3): toda função/hook
pública que um desktop completo precisa. Componentes prontos (§4) são conveniência opcional,
headless-first, nunca o único acesso a uma capacidade. O dev escreve lógica livremente
(Context API, estado, efeitos); a DX remove a necessidade de conhecer o mecanismo, não a lógica.

## 1. Princípios
- **Capacidades primeiro:** toda capacidade = função imperativa pública (`getInstalledApps()`)
  + hook reativo (`useApps()`) sobre o MESMO core/store. O dev escolhe; nenhuma exige componente.
- **Lógica é do dev:** Context API, providers próprios, estado local, efeitos — liberados e esperados.
- **Construir do zero é caminho de primeira classe:** um desktop 100% com componentes próprios do
  dev, usando só funções/hooks, é tão suportado quanto usar presets.
- **Tipado e honesto:** `status`, `supported:false`/`has*()` para hardware ausente; nunca lança.
- **Mock parity:** toda função/hook roda em `<MockDesktop>` no navegador.
- **Sem beco sem saída:** `shell.rpc(rota,args)` tipado para o que não estiver no catálogo.

## 2. Forma da API
```ts
// imperativo (fora ou dentro de React)
const apps = await getInstalledApps();      // {id,name,description?,icon,categories,exec}[]
const nets = await getWifiNetworks();       // {ssid,signal,security,known,active}[]
await connectWifi("MinhaRede", "senha");
await setNightLight({ enabled: true, temperature: 4000 });
// reativo (dentro de React)
const { apps, status } = useApps({ query: "term" });
const wifi = useWifi();                     // {present,enabled,networks,active,connect,...}
// lógica do dev, livre
const MyCtx = createContext(...); function MyProvider(){ const a = useApps(); ... }
```

## 3. Catálogo de capacidades (o contrato)
Presença/suporte em tudo: `has*()`/`supported`. [P] = proposto além do SPEC 7.2 (vira contrato por ADR).

### A. Apps e lançamento
| Capacidade | Função | Hook | Ações |
|---|---|---|---|
| Apps instalados (nome,ícone,categorias,descrição,exec) | getInstalledApps(), searchApps(q), getApp(id) | useApps({query,category}) | launchApp(id), launchWithFiles(id,files), pinApp/unpinApp |
| Recentes / rodando | getRecentApps(), getRunningApps() | useRecentApps() | — |
| Ícone | getAppIcon(id,size) | — | — |

### B. Janelas e workspaces
| Capacidade | Função | Hook | Ações |
|---|---|---|---|
| Janelas (id,título,appId,workspace,saída,geometria,estado,urgência,pid,ícone) | getWindows(), getWindow(id), getFocusedWindow() | useWindows(filtro), useFocusedWindow() | focus,close,minimize,maximize,fullscreen,moveToWorkspace,moveToOutput,setGeometry,raise |
| Workspaces | getWorkspaces(), getActiveWorkspace() | useWorkspaces() | create,remove,activate,rename |

### C. Monitores, brilho, night light, tema, wallpaper
| Capacidade | Função | Hook | Ações |
|---|---|---|---|
| Monitores (modos,escala,posição,ativo,make/model) | getOutputs() | useOutputs() | setLayout('single'\|'extend'\|'mirror'\|custom), setMode,setScale,setPosition,enable,setPrimary |
| Brilho | getBrightness(out?), hasBacklight() | useBrightness(out?) | setBrightness(v) |
| Night light (filtro azul) | getNightLight() | useNightLight() | setNightLight({enabled,temperature,schedule}) |
| Tema claro/escuro/acento | getTheme() | useTheme() | setScheme('light'\|'dark'\|'auto'), setAccent |
| Wallpaper | getWallpaper(out?) | useWallpaper() | setWallpaper(out,path,mode) |

### D. Rede: conectividade, Wi-Fi, LAN
| Capacidade | Função | Hook | Ações |
|---|---|---|---|
| Internet/conectividade | getConnectivity() {online,level,type} | useConnectivity() | — |
| Presença de hardware | hasWifi(), hasEthernet() | — | — |
| Wi-Fi dispositivo | getWifiDevice() | useWifi() | setWifiEnabled(bool) |
| Redes Wi-Fi | scanWifi(), getWifiNetworks(), getSavedNetworks() | useWifi() | connectWifi(ssid,senha?), disconnectWifi(), forgetWifi(ssid) |
| Ethernet/LAN | getEthernetDevices() {connected,carrier,speed} | useEthernet() | — |

### E. Bluetooth
| Capacidade | Função | Hook | Ações |
|---|---|---|---|
| Presença/estado | hasBluetooth(), getBluetooth() {powered,discovering} | useBluetooth() | setPowered(bool), startDiscovery/stopDiscovery |
| Dispositivos (tipo,pareado,conectado,bateria) | getBluetoothDevices() | useBluetooth() | pair,connect,disconnect,forget |

### F. Áudio
| Capacidade | Função | Hook | Ações |
|---|---|---|---|
| Saídas/entradas/padrão/streams | hasAudio(), getAudio() | useAudio() | setVolume(node,v), mute, setDefaultOutput/Input, moveStream |
| Streams por app | getAudioStreams() | useAudio() | setStreamVolume, setStreamMute |

### G. Energia
| Capacidade | Função | Hook | Ações |
|---|---|---|---|
| Bateria/AC | hasBattery(), getBattery() | usePower() | — |
| Perfil de energia | getPowerProfile() | usePower() | setPowerProfile('balanced'\|'performance'\|'power-saver') |

### H. Notificações, tray, clipboard
| Capacidade | Função | Hook | Ações |
|---|---|---|---|
| Notificações | getNotifications(), getDnd() | useNotifications() | dismiss,invoke(id,action),clear,setDnd, notify({title,body,icon,actions}) |
| Tray | getTrayItems(), getTrayMenu(id) | useTray() | activate,secondaryActivate,scroll,triggerMenu |
| Clipboard | getClipboard() {mimetypes,content} | useClipboard() | copy,paste,clear |

### I. Sessão, idle, input, atalhos
| Capacidade | Função | Hook | Ações |
|---|---|---|---|
| Sessão/usuário | getSession(), getUser() | useSession() | lock,unlock(senha),logout,suspend,reboot,poweroff |
| Idle | getIdle() | useIdle({after,onIdle}) | inhibit() |
| Teclado/ponteiro | getKeyboardLayouts(), getPointerConfig() | useInput() | setLayout,setRepeat,setPointerSpeed,setNaturalScroll |
| Atalhos | registerShortcut(chord,fn) | useShortcut(chord,fn) | unregister |

### J. [P] Propostos (comuns em desktops; viram contrato por ADR)
| Capacidade | Função | Hook | Ações |
|---|---|---|---|
| Mídia (MPRIS) | getMediaPlayers() | useMedia() | playPause,next,prev,seek |
| Captura | screenshot(target), startScreencast() | — | stopScreencast() |
| Arquivos/portais | openFilePicker(), saveFilePicker(), openWith(app,files) | — | — |
| Lugares XDG | getPlaces() | usePlaces() | — |
| Drag-and-drop | — | useDrag/useDrop | — |

## 4. Componentes prontos = opcionais, headless-first
`<Desktop preset>`, `<Panel>`, `<Dock>`, `<Launcher>`, `<QuickSettings>`, `<NotificationCenter>`,
`<Tray>`, `<AltTab>`, `<LockScreen>`, `<OSD>` existem como conveniência. Regras: (a) todo componente
é construível do zero com as funções/hooks do §3; (b) nenhum componente é o único acesso a uma
capacidade; (c) customização = construir seu próprio componente com os dados, não "alguns estilos";
(d) headless/asChild para quem quer só o comportamento.

## 5. MockDesktop e gates
- `<MockDesktop state>`: paridade de TODA função/hook do §3 + teste + exemplo.
- Gate novo: um example **from-scratch** entrega um desktop completo usando APENAS funções/hooks +
  componentes próprios do dev (zero componentes prontos). Prova o poder.
- `gnome-like` importa só `@shellkit/react`; guia de 15 min; nenhuma feature exige Wayland/DBus.
- Ações de escrita: teste real em hardware/VM (SPEC 7.4).

## 6. Estabilidade
Congela em M7; evolução aditiva; [P] entra por ADR. Sem patch Servo para DX (ADR-0013).