# SDK-DX — a camada "júnior-friendly" do @shellkit/react

Complementa SPEC 7.1–7.4. O catálogo de hooks (7.2) continua a fonte única do contrato;
este doc define a **camada de experiência** por cima: presets, componentes prontos, slots,
headless e escape hatches. Mesmo modelo do domicile (a página web É o desktop; componentes
são pacotes npm), porém com baterias incluídas para que um júnior componha um desktop
completo sem tocar em Wayland/DBus/DRM.

## 1. Princípios
- **Disclosure progressivo:** 3 camadas sobre o MESMO contrato, não APIs paralelas.
- **Defaults que funcionam:** zero-config produz um desktop usável.
- **Convenção > configuração;** props/slots para ajustar; headless para restilizar tudo.
- **Tipado e honesto:** todo hook tem `status` e `supported:false` (nunca lança).
- **Mock parity:** a mesma árvore roda em `<MockDesktop>` no navegador, sem compositor.
- **Sem beco sem saída:** escape hatch (`shell.rpc`, layout fn, chrome custom) sempre disponível.

## 2. As três camadas
### Camada 0 — desktop em 1 linha
```tsx
import { Desktop } from "@shellkit/react";
export default () => <Desktop preset="floating" theme="auto" />;
```
Presets: `floating`, `tiling`, `gnome`, `minimal`.

### Camada 1 — compor componentes prontos
```tsx
<Desktop theme="auto" accent="#0bbf8e">
  <Output>
    <Wallpaper src="/wall.jpg" />
    <Windows />
    <Layer z={10}>
      <Panel position="top">
        <Launcher.Button /><WorkspaceSwitcher /><Tray />
        <QuickSettings.Trigger /><Clock format="HH:mm" />
      </Panel>
      <Dock position="bottom" favorites={["firefox", "foot"]} />
    </Layer>
    <Layer z={20}>
      <Launcher /><QuickSettings /><NotificationCenter /><AltTab /><OSD />
    </Layer>
    <LockScreen />
  </Output>
</Desktop>
```
Slots e headless sem sair da camada:
```tsx
<Panel position="top" height={36} blur>
  <Panel.Start><Launcher.Button /></Panel.Start>
  <Panel.Center><Clock /></Panel.Center>
  <Panel.End><Tray /><QuickSettings.Trigger /></Panel.End>
</Panel>
<QuickSettings asChild>{({ wifi, audio, battery }) => <MeuPainel … />}</QuickSettings>
```

### Camada 2 — hooks, headless, escape hatches
```tsx
const { windows, focus, setGeometry } = useWindows({ workspace: "current" });
<WindowFrame window={w} chrome="custom">…</WindowFrame>
<Windows layout={(wins, area) => myTiling(wins, area)} />
import { shell } from "@shellkit/core";
await shell.windows.setGeometry(id, rect);
defineDesktop({ windowRules: […], focus: "click", keybindings: { "Super+Return": "launch:foot" } });
```

## 3. Componente pronto → hook por baixo (o que o júnior NÃO implementa)
| Recurso | Componente | Hook | Escape hatch |
|---|---|---|---|
| Janelas/decoração | `<Windows/>`,`<WindowFrame>` | useWindows | chrome="custom", setGeometry |
| Barra/dock | `<Panel>`,`<Dock>` | slots | asChild |
| Launcher/IME | `<Launcher>` | useApps | render-prop |
| Quick settings | `<QuickSettings>` | useNetwork/useAudio/useBrightness/useTheme | headless |
| Notificações/tray | `<NotificationCenter>`,`<Tray>` | useNotifications/useTray | render-prop |
| Alt-tab/workspaces | `<AltTab>`,`<WorkspaceSwitcher>` | useWorkspaces | custom |
| Lock/OSD | `<LockScreen>`,`<OSD>` | useSession/useIdle | custom |
| Tema | `<Desktop theme accent>` + CSS vars | useTheme | tokens |

## 4. Temas e tokens
CSS variables + `<Desktop theme accent>`; claro/escuro/auto; tokens de raio/espaço/tipografia.
Fontes do sistema (FontFaceSet ausente no Servo — lição S1); não depender de @font-face dinâmico.

## 5. MockDesktop
`@shellkit/react/testing` expõe `<MockDesktop state={…}>`: mesma árvore, no navegador, sem
compositor. Todo hook e componente do catálogo tem paridade no mock + teste. É o que permite
ao júnior desenvolver e ao CI rodar sem GPU.

## 6. Extensibilidade
Componentes são pacotes npm (`<Panel><WeatherWidget/></Panel>`); slots registry; políticas
declarativas via `defineDesktop`; layouts como função pura; `shell.rpc(rota,args)` tipado para
qualquer coisa não coberta. Nunca há teto.

## 7. Gates de DX (mensuráveis)
- Um dev novo cria o `minimal` seguindo só o guia de 15 min.
- O `gnome-like` importa APENAS `@shellkit/react` (lint de imports em CI).
- Todo hook do catálogo 7.2 tem paridade no MockDesktop + teste + exemplo documentado.
- Nenhuma feature da seção 1 do SPEC exige conhecimento de Wayland/DBus.
- Ações de escrita exigem teste real em hardware/VM (SPEC 7.4), não só mock.

## 8. Estabilidade e non-goals
Congela em M7 (shellkit-protocol v1 + core + react); evolução aditiva. **Sem novos patches no
Servo para a camada DX** (ADR-0013; orçamento 590/600): DX é JS/TS puro sobre o core. Vue/Svelte
e XWayland ficam pós-1.0 (M9).

## 9. Contrato vs proposto
Camadas 0/1/2, catálogo de componentes, slots/asChild, MockDesktop parity e os gates da §7 são
CONTRATO a partir do ADR-0014. Nomes de componentes podem ser refinados por ADR antes de M7;
a cobertura (toda feature da seção 1 alcançável) não pode encolher.