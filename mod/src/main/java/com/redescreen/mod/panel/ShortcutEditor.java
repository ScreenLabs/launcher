package com.redescreen.mod.panel;

import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.Keys;
import com.redescreen.mod.ScreenMod;
import com.redescreen.mod.core.Chrome;
import com.redescreen.mod.core.Feature;
import com.redescreen.mod.core.Paint;
import com.redescreen.mod.core.Rect;
import com.redescreen.mod.core.Shortcut;
import com.redescreen.mod.core.ShortcutsLayout;
import com.redescreen.mod.menu.Art;
import com.redescreen.mod.menu.Fonts;
import com.redescreen.mod.menu.MenuButton;
import com.redescreen.mod.menu.SlimeWidget;
import com.redescreen.mod.menu.StyledScreen;
import com.redescreen.mod.menu.Textures;
import com.redescreen.mod.shortcuts.ItemIcons;
import com.redescreen.mod.shortcuts.WheelPainter;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Objects;
import java.util.function.Consumer;
import net.minecraft.client.gui.components.EditBox;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;

/**
 * Onde o jogador monta a roda de atalhos: quantos são, em que ordem, e o nome, o
 * comando e o ícone de cada um. Vale na hora; um atalho ainda sem comando fica só
 * aqui, até ganhar um.
 */
public final class ShortcutEditor extends StyledScreen {

    /** O que está escrito agora, mesmo que ainda não sirva. */
    private record Draft(String label, String command, String icon) {

        Shortcut shortcut() {
            return Shortcut.of(label, command, icon);
        }

        String shown() {
            Shortcut ready = shortcut();

            return ready != null ? ready.label() : label.isBlank() ? "Novo" : label.strip();
        }
    }

    private static final int NONE = Integer.MIN_VALUE;

    /** A primeira que couber. */
    private static final List<String> HINTS = List.of("Arraste na roda para trocar de lugar", "Arraste para trocar de lugar", "Arraste para trocar");

    private static final String RESET = "Voltar ao padrão";

    private static final String REMOVE = "Tirar";

    private static final String[] NEW_ICONS = { "nether_star", "ender_pearl", "diamond", "tripwire_hook", "clock", "bell", "cake", "beacon" };

    private final List<Draft> drafts = new ArrayList<>();

    /** A roda de quando a tela abriu, para apagar o único comando letra por letra não guardar só o começo dele. */
    private List<Shortcut> before;

    private int chosen;

    /** Os itens do jogo, lidos na primeira vez que a tela abre. */
    private List<ItemIcons.Choice> items;

    private String query = "";

    private List<WheelPainter.Slice> slices = List.of();

    private ShortcutsLayout layout;

    private KeyChoice choice;

    private KeyLine keyLine;

    private EditBox name;

    private EditBox command;

    private EditBox search;

    private IconGrid grid;

    private MenuButton remove;

    private MenuButton add;

    private MenuButton reset;

    /** O botão que apaga algo e espera um segundo clique, ou {@code null}. */
    private MenuButton asking;

    /** A tecla que ainda não subiu, ou {@link #NONE}. */
    private int held = NONE;

    /** A caixa em que se vai digitar assim que o clique ou a tecla de agora terminar, ou {@code null}. */
    private EditBox next;

    /** O jogador já sabe que os atalhos sem comando não ficam guardados. */
    private boolean warned;

    /** Trocar de atalho escreve nas caixas, e isso não é o jogador digitando. */
    private boolean filling;

    public ShortcutEditor(Screen parent) {
        super(Component.literal("Editar os atalhos"), parent, Feature.SHORTCUTS);
        load(ScreenMod.shortcuts());
        before = ScreenMod.settings().wheel();
    }

    private void load(List<Shortcut> shortcuts) {
        drafts.clear();
        for (Shortcut shortcut : shortcuts) drafts.add(new Draft(shortcut.label(), shortcut.command(), shortcut.icon()));
        if (drafts.isEmpty()) drafts.add(fresh());
        chosen = 0;
    }

    /** Um atalho em branco, com um ícone que a roda ainda não tem. */
    private Draft fresh() {
        for (String icon : NEW_ICONS) {
            String id = "minecraft:" + icon;
            if (drafts.stream().noneMatch(draft -> id.equals(draft.icon))) return new Draft("", "", id);
        }

        return new Draft("", "", "minecraft:paper");
    }

    @Override
    protected void build() {
        layout = ShortcutsLayout.compute(width, height);
        if (items == null) items = ItemIcons.all();
        if (choice == null) choice = new KeyChoice(minecraft, this::rebuildWidgets);
        chosen = Math.min(chosen, drafts.size() - 1);
        asking = null;
        redraw();
        for (Rect box : List.of(layout.name(), layout.command(), layout.search())) for (boolean lit : new boolean[] { false, true }) field(box, lit);

        addRenderableWidget(new WheelChooser(this, layout.wheel(), () -> slices, () -> chosen, this::choose, this::swap));
        name = box(layout.name(), 0, "Nome do atalho", "Mina", Shortcut.MAX_LABEL, text -> change(new Draft(text, draft().command, draft().icon)));
        command = box(layout.command(), 6, "Comando do atalho", "warp mina", Shortcut.MAX_COMMAND, this::command);
        search = box(layout.search(), 0, "Procurar um ícone", "Procurar: espada, baú...", 40, this::search);
        grid = new IconGrid(this, layout, items, () -> Objects.requireNonNullElse(draft().icon, ""), id -> change(new Draft(draft().label, draft().command, id)));
        addRenderableWidget(grid);

        remove = button(layout.remove(), REMOVE, Chrome.Look.QUIET, this::remove);
        add = button(layout.add(), drafts.size() < Shortcut.MAX ? "Adicionar" : "Máximo: " + Shortcut.MAX, Chrome.Look.QUIET, this::add);
        reset = button(layout.reset(), RESET, Chrome.Look.QUIET, this::reset);
        button(layout.done(), "Pronto", Chrome.Look.PLAY, this::onClose);
        keyLine = new KeyLine(this, choice, layout.key(), Keys.SHORTCUTS, "atalhos", "na Rede Screen");
        addRenderableWidget(keyLine.cap());

        fill();
        search.setValue(query);
        grid.reveal();
        ScreenMod.guarded(Feature.SLIME, "montar nos atalhos", () -> addRenderableWidget(new SlimeWidget(this, layout.slime(), null, () -> false)));
    }

    private MenuButton button(Rect rect, String label, Chrome.Look look, Runnable action) {
        return addRenderableWidget(new MenuButton(this, rect, Component.literal(label), look, null, action));
    }

    /** Uma caixa de texto do jogo sem a moldura dele; {@code before} é o espaço para algo à esquerda do texto. */
    private EditBox box(Rect rect, int before, String label, String hint, int max, Consumer<String> typed) {
        EditBox box = new EditBox(font, rect.x() + 5 + before, rect.y() + 4, rect.w() - 9 - before, rect.h() - 6, Component.literal(label));
        box.setBordered(false);
        box.setMaxLength(max);
        box.setTextColor(Paint.INK);
        box.setHint(Component.literal(hint).withColor(Paint.FAINT & 0xFFFFFF));
        box.setResponder(text -> {
            if (!filling) guarded("escrever", () -> typed.accept(text));
        });

        return addRenderableWidget(box);
    }

    private Draft draft() {
        return drafts.get(chosen);
    }

    private void fill() {
        filling = true;
        name.setValue(draft().label);
        command.setValue(draft().command);
        // O começo do texto é o que diz qual é; o cursor no fim esconderia ele num comando comprido.
        name.moveCursorToStart(false);
        command.moveCursorToStart(false);
        filling = false;
    }

    private void choose(int index) {
        // A busca era do ícone do outro atalho.
        if (index != chosen) search.setValue("");
        chosen = index;
        fill();
        grid.reveal();
    }

    private void swap(int from, int to) {
        Collections.swap(drafts, from, to);
        chosen = to;
        apply();
        fill();
        grid.reveal();
    }

    private void change(Draft draft) {
        drafts.set(chosen, draft);
        apply();
    }

    /** A barra já está desenhada na caixa; quem digita ou cola outra não precisa dela. */
    private void command(String text) {
        warned = false;
        if (text.startsWith("/")) command.setValue(text.substring(1));
        else change(new Draft(draft().label, text, draft().icon));
    }

    private void search(String text) {
        query = text;
        grid.search(text);
    }

    private void remove() {
        if (drafts.size() == 1 || !draft().command.isBlank() && !confirmed(remove, "Certeza?")) return;

        drafts.remove(chosen);
        chosen = Math.max(0, chosen - 1);
        // Tirar é uma escolha: o que saiu não volta por falta de outro.
        before = null;
        apply();
        rebuildWidgets();
    }

    private void add() {
        if (drafts.size() == Shortcut.MAX) return;

        drafts.add(fresh());
        chosen = drafts.size() - 1;
        query = "";
        warned = false;
        redraw();
        rebuildWidgets();
        next = name;
    }

    private void reset() {
        if (!confirmed(reset, "Clique de novo")) return;

        load(ScreenMod.config().shortcuts());
        before = null;
        apply();
        rebuildWidgets();
    }

    /** Apagar o que o jogador montou pede dois cliques no mesmo botão; {@code true} é o segundo. */
    private boolean confirmed(MenuButton button, String question) {
        boolean sure = asking == button;
        calm();
        if (sure) return true;

        asking = button;
        button.setMessage(Component.literal(question));

        return false;
    }

    private void calm() {
        asking = null;
        remove.setMessage(Component.literal(REMOVE));
        reset.setMessage(Component.literal(RESET));
    }

    /** Guarda os que já têm comando; sem nenhum, fica o que estava. Iguais aos do servidor, voltam a acompanhar os dele. */
    private void apply() {
        List<Shortcut> ready = drafts.stream().map(Draft::shortcut).filter(Objects::nonNull).toList();
        ScreenMod.change(settings -> settings.withWheel(Shortcut.kept(ready, before, ScreenMod.config().shortcuts())));
        redraw();
    }

    private void redraw() {
        slices = drafts.stream().map(draft -> new WheelPainter.Slice(draft.shown(), ItemIcons.stack(draft.icon), draft.shortcut() == null)).toList();
    }

    @Override
    protected void behind(Frame graphics) {
        veil(graphics, minecraft.level == null ? 0xB0 : 0xA6);
    }

    @Override
    protected void paint(Frame graphics, int mouseX, int mouseY) {
        remove.active = drafts.size() > 1;
        add.active = drafts.size() < Shortcut.MAX;
        reset.active = ScreenMod.settings().wheel() != null || drafts.size() != ScreenMod.config().shortcuts().size();
        grid.hover(mouseX, mouseY);

        Rect sheet = layout.sheet();
        Art.plate(graphics, textures(), "sheet", sheet, () -> Chrome.sheet(sheet.w(), sheet.h()));
        Rect title = layout.title();
        text(graphics, Fonts.Face.TITLE, "Atalhos", title.x(), Fonts.centred(Fonts.Face.TITLE, title.y(), title.h()), Paint.INK);
        keyLine.paint(graphics);

        label(graphics, layout.nameLabel(), "Nome", "", Paint.MUTED);
        label(graphics, layout.commandLabel(), "Comando", draft().shortcut() != null ? "" : warned ? "sem ele, não fica salvo" : "falta o comando", Paint.WARN);
        label(graphics, layout.iconLabel(), "Ícone", grid.name(), Paint.INK);
        Rect hint = layout.hint();
        String fitting = HINTS.stream().filter(text -> width(Fonts.Face.SMALL, text) <= hint.w()).findFirst().orElse("");
        if (drafts.size() > 1 && !fitting.isEmpty())
            text(graphics, Fonts.Face.SMALL, fitting, hint.x(), Fonts.centred(Fonts.Face.SMALL, hint.y(), hint.h()), Paint.MUTED);
        field(graphics, layout.name(), name);
        field(graphics, layout.command(), command);
        field(graphics, layout.search(), search);
        graphics.drawString(font, Component.literal("/"), layout.command().x() + 5, layout.command().y() + 4, Paint.PRIMARY, true);
    }

    private void label(Frame graphics, Rect line, String label, String note, int color) {
        int y = Fonts.centred(Fonts.Face.SMALL, line.y(), line.h() - 2);
        text(graphics, Fonts.Face.SMALL, label, line.x() + 1, y, Paint.MUTED);
        if (note.isEmpty()) return;

        String shown = fit(Fonts.Face.SMALL, note, line.w() - width(Fonts.Face.SMALL, label) - 10);
        text(graphics, Fonts.Face.SMALL, shown, line.right() - width(Fonts.Face.SMALL, shown) - 1, y, color);
    }

    private Textures.Entry field(Rect rect, boolean lit) {
        return textures().get("field/" + rect.w() + "x" + rect.h() + (lit ? "/lit" : ""), () -> Chrome.field(rect.w(), rect.h(), lit));
    }

    private void field(Frame graphics, Rect rect, EditBox box) {
        Art.draw(graphics, field(rect, box.isFocused()), rect.x(), rect.y());
    }

    @Override
    public boolean mouseClicked(MouseButtonEvent event, boolean doubled) {
        if (!alive()) return false;
        if (choice.clicked(event, keyLine)) return true;
        if (asking != null && !asking.isMouseOver(event.x(), event.y())) calm();
        if (super.mouseClicked(event, doubled)) {
            startTyping();
            return true;
        }

        // A moldura da caixa também é a caixa.
        for (EditBox box : List.of(name, command, search)) {
            Rect frame = box == name ? layout.name() : box == command ? layout.command() : layout.search();
            if (!frame.contains(event.x(), event.y())) continue;

            setFocused(box);
            return true;
        }
        setFocused(null);

        return false;
    }

    @Override
    public boolean keyPressed(KeyEvent event) {
        if (!alive()) return false;
        if (choice.pressed(event)) return true;
        // Segurar Enter repete a tecla, e isso não é o segundo clique que "Tirar" pede.
        if (event.isSelection() && event.key() == held && getFocused() instanceof MenuButton) return true;
        held = event.key();

        boolean handled = super.keyPressed(event);
        startTyping();
        if (asking != null && getFocused() != asking) calm();

        return handled;
    }

    @Override
    public boolean keyReleased(KeyEvent event) {
        held = NONE;

        return super.keyReleased(event);
    }

    /** O jogo põe o foco no botão só depois de ele agir; por isso a caixa espera até aqui. */
    private void startTyping() {
        if (next == null) return;

        setFocused(next);
        next = null;
    }

    /** Um atalho sem comando não fica guardado: na primeira vez a tela mostra qual é, em vez de sumir com ele. */
    @Override
    public void onClose() {
        int missing = drafts.stream().map(Draft::shortcut).toList().indexOf(null);
        if (alive() && missing >= 0 && !warned) {
            warned = true;
            choose(missing);
            next = command;
            return;
        }

        super.onClose();
    }

    @Override
    public void removed() {
        ScreenMod.saveSettings();
        super.removed();
    }
}
