package com.redescreen.mod.dev;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * O que as variáveis de ambiente de desenvolvimento pedem. Sem nenhuma delas o
 * mod não faz nada de diferente.
 *
 * @param shot      onde gravar uma captura do menu antes de fechar o jogo, ou {@code null}
 * @param window    tamanho de janela e escala de GUI para a captura, ou {@code null}
 * @param breakMenu o menu falha de propósito, para provar a volta ao menu do jogo
 * @param server    endereço que entra no lugar do servidor do {@code screen.json}, ou {@code null}
 * @param clicks    cliques (em pixels de GUI) dados antes da captura, um a um, na ordem
 * @param returning antes do primeiro clique, finge que o jogador acabou de sair do servidor do Screen
 * @param preview   arquivo com uma mensagem "abrir" do servidor, aberta por cima do menu, ou {@code null}
 * @param scroll    quantos pixels de GUI rolar a prévia para baixo antes dos cliques
 * @param hover     onde fingir que o mouse está na prévia (pixels de GUI), ou {@code null}
 * @param open      tela do Péricles aberta por cima do menu antes dos cliques ({@code panel} ou {@code hud}), ou {@code null}
 */
public record DevOptions(String shot, Window window, boolean breakMenu, String server, List<Click> clicks, boolean returning, String preview, int scroll, Click hover, List<String> acts, String open) {

    public record Window(int width, int height, int scale) {
    }

    public record Click(int x, int y) {
    }

    private static final int MAX_CLICK = 10_000;

    private static final int MAX_SCROLL = 100_000;

    private static final List<String> ACTS = List.of("esc", "cover", "back", "replace");

    private static final List<String> SCREENS = List.of("panel", "hud");

    private static final Pattern WINDOW = Pattern.compile("(\\d{1,5})x(\\d{1,5})@(\\d)");

    public static DevOptions from(Map<String, String> env) {
        String shot = env.get("SCREEN_MOD_SHOT");
        if (shot != null && shot.isBlank()) shot = null;

        String window = env.get("SCREEN_MOD_WINDOW");

        String server = env.get("SCREEN_MOD_SERVER");
        server = server == null || server.isBlank() ? null : server.trim();

        String clicks = env.get("SCREEN_MOD_CLICK");

        String preview = env.get("SCREEN_MOD_PREVIEW");
        preview = preview == null || preview.isBlank() ? null : preview.trim();

        return new DevOptions(shot, window == null ? null : parseWindow(window), "1".equals(env.get("SCREEN_MOD_BREAK")), server,
                clicks == null ? List.of() : parseClicks(clicks), "1".equals(env.get("SCREEN_MOD_RETURNING")), preview, parseScroll(env.get("SCREEN_MOD_SCROLL")), parseHover(env.get("SCREEN_MOD_HOVER")), parseActs(env.get("SCREEN_MOD_ACT")), parseOpen(env.get("SCREEN_MOD_OPEN")));
    }

    /** {@code "<largura>x<altura>@<escala>"}; qualquer outra coisa é {@code null}. */
    public static Window parseWindow(String text) {
        Matcher matcher = WINDOW.matcher(text.trim());
        if (!matcher.matches()) return null;

        int width = Integer.parseInt(matcher.group(1));
        int height = Integer.parseInt(matcher.group(2));
        int scale = Integer.parseInt(matcher.group(3));
        if (width < 320 || width > 7680 || height < 240 || height > 7680 || scale < 1 || scale > 8) return null;

        return new Window(width, height, scale);
    }

    /** {@code "<x>,<y>"}, um ponto só; qualquer outra coisa é {@code null}. */
    public static Click parseHover(String text) {
        if (text == null) return null;

        List<Click> points = parseClicks(text);

        return points.size() == 1 ? points.get(0) : null;
    }

    /**
     * {@code "esc,cover,back,replace"}: passos dados na prévia, um de cada vez, antes dos cliques.
     * {@code esc} aperta Esc, {@code cover} põe outra tela por cima, {@code back} devolve a prévia
     * (como uma dialog faz ao fechar) e {@code replace} redesenha a prévia com o token seguinte.
     * Um passo desconhecido e a lista inteira é ignorada.
     */
    public static List<String> parseActs(String text) {
        if (text == null || text.isBlank()) return List.of();

        List<String> acts = new ArrayList<>();
        for (String part : text.split(",")) {
            String act = part.trim().toLowerCase(java.util.Locale.ROOT);
            if (!ACTS.contains(act)) return List.of();

            acts.add(act);
        }

        return List.copyOf(acts);
    }

    /** {@code "panel"} ou {@code "hud"}; qualquer outra coisa é {@code null}. */
    public static String parseOpen(String text) {
        if (text == null) return null;

        String screen = text.trim().toLowerCase(java.util.Locale.ROOT);

        return SCREENS.contains(screen) ? screen : null;
    }

    /** Um número de 0 a 100000; qualquer outra coisa é 0. */
    public static int parseScroll(String text) {
        if (text == null) return 0;

        try {
            int scroll = Integer.parseInt(text.trim());

            return scroll < 0 || scroll > MAX_SCROLL ? 0 : scroll;
        } catch (NumberFormatException error) {
            return 0;
        }
    }

    /** {@code "<x>,<y>;<x>,<y>"}. Um pedaço errado e a lista inteira é ignorada. */
    public static List<Click> parseClicks(String text) {
        List<Click> clicks = new ArrayList<>();

        for (String part : text.split(";", -1)) {
            String[] pair = part.trim().split(",", -1);
            if (pair.length != 2) return List.of();

            try {
                int x = Integer.parseInt(pair[0].trim());
                int y = Integer.parseInt(pair[1].trim());
                if (x < 0 || y < 0 || x > MAX_CLICK || y > MAX_CLICK) return List.of();

                clicks.add(new Click(x, y));
            } catch (NumberFormatException error) {
                return List.of();
            }
        }

        return List.copyOf(clicks);
    }
}
