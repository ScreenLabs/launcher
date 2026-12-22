package com.redescreen.mod.panel;

import com.redescreen.mod.ClientApi;
import com.redescreen.mod.ClientApi.Frame;
import com.redescreen.mod.core.Chrome;
import com.redescreen.mod.core.Paint;
import com.redescreen.mod.core.Search;
import com.redescreen.mod.core.ShortcutsLayout;
import com.redescreen.mod.menu.Art;
import com.redescreen.mod.menu.ButtonHost;
import com.redescreen.mod.menu.Fonts;
import com.redescreen.mod.menu.Textures;
import com.redescreen.mod.shortcuts.ItemIcons;
import java.util.List;
import java.util.function.Consumer;
import java.util.function.Supplier;
import net.minecraft.client.gui.narration.NarrationElementOutput;
import net.minecraft.client.input.InputWithModifiers;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;

/** Todos os itens do jogo numa grade que rola, para escolher o ícone de um atalho com o mouse ou com as setas. */
final class IconGrid extends ClientApi.GameButton {

    private static final int CELL = ShortcutsLayout.CELL;

    private final ButtonHost host;

    private final ShortcutsLayout layout;

    private final List<ItemIcons.Choice> all;

    private final Supplier<String> chosen;

    private final Consumer<String> choose;

    private List<ItemIcons.Choice> shown;

    /** A primeira linha à vista. */
    private int top;

    private boolean scrolling;

    /** O item sob o mouse, ou {@code null}. */
    private ItemIcons.Choice hovered;

    IconGrid(ButtonHost host, ShortcutsLayout layout, List<ItemIcons.Choice> all, Supplier<String> chosen, Consumer<String> choose) {
        super(layout.grid().x(), layout.grid().y(), layout.grid().w(), layout.grid().h(), Component.literal("Ícone"));
        this.host = host;
        this.layout = layout;
        this.all = all;
        this.shown = all;
        this.chosen = chosen;
        this.choose = choose;
        cell(true, false);
        cell(false, true);
    }

    void search(String query) {
        shown = all.stream().filter(choice -> Search.matches(query, choice.name(), choice.id())).toList();
        top = 0;
    }

    /** Rola até o item escolhido, se ele está na lista. */
    void reveal() {
        int index = index();
        if (index < 0) return;

        int row = index / layout.columns();
        if (row < top) scroll(row);
        if (row >= top + layout.rows()) scroll(row - layout.rows() + 1);
    }

    /** O nome do item sob o mouse ou, sem ele, o do escolhido. */
    String name() {
        return hovered != null ? hovered.name() : chosenName();
    }

    private String chosenName() {
        return all.stream().filter(choice -> choice.id().equals(chosen.get())).map(ItemIcons.Choice::name).findFirst().orElse("");
    }

    private int rows() {
        return (shown.size() + layout.columns() - 1) / layout.columns();
    }

    private int last() {
        return Math.max(0, rows() - layout.rows());
    }

    private void scroll(int to) {
        top = Math.clamp(to, 0, last());
    }

    private int index() {
        for (int i = 0; i < shown.size(); i++) if (shown.get(i).id().equals(chosen.get())) return i;

        return -1;
    }

    private void pick(int index) {
        choose.accept(shown.get(index).id());
    }

    @Override
    public void onPress(InputWithModifiers input) {
    }

    @Override
    public void onClick(MouseButtonEvent event, boolean doubled) {
        scrolling = event.x() >= getX() + width - ShortcutsLayout.BAR;
        int cell = layout.cell(event.x(), event.y());
        int index = top * layout.columns() + cell;

        if (scrolling) drag(event.y());
        else if (cell >= 0 && index < shown.size()) pick(index);
    }

    private void drag(double y) {
        double grip = grip();
        scroll((int) Math.round((y - getY() - grip / 2) / Math.max(1, height - grip) * last()));
    }

    private int grip() {
        return Math.max(10, height * layout.rows() / Math.max(1, Math.max(layout.rows(), rows())));
    }

    @Override
    protected void onDrag(MouseButtonEvent event, double dx, double dy) {
        if (scrolling) drag(event.y());
    }

    @Override
    public boolean mouseScrolled(double x, double y, double across, double down) {
        if (!isMouseOver(x, y) || down == 0) return false;

        scroll(top + (down > 0 ? -1 : 1));
        return true;
    }

    @Override
    public boolean keyPressed(KeyEvent event) {
        int by = event.isLeft() ? -1 : event.isRight() ? 1 : event.isUp() ? -layout.columns() : event.isDown() ? layout.columns() : 0;
        if (by == 0) return super.keyPressed(event);

        int now = index();
        int next = now < 0 ? 0 : now + by;
        // Na ponta da grade a seta sai dela, como em qualquer botão.
        if (next < 0 || next >= shown.size()) return super.keyPressed(event);

        pick(next);
        reveal();
        return true;
    }

    private Textures.Entry cell(boolean on, boolean lit) {
        return host.textures().get("cell/" + on + lit, () -> Chrome.chip(CELL, CELL, on, lit));
    }

    /** {@code mouseX} e {@code mouseY} decidem o item em destaque; o resto o botão desenha sozinho. */
    void hover(double mouseX, double mouseY) {
        int cell = layout.cell(mouseX, mouseY);
        int index = top * layout.columns() + cell;
        hovered = cell >= 0 && index < shown.size() ? shown.get(index) : null;
    }

    @Override
    protected void paintButton(Frame graphics) {
        for (int i = 0; i < layout.columns() * layout.rows() && top * layout.columns() + i < shown.size(); i++) {
            ItemIcons.Choice choice = shown.get(top * layout.columns() + i);
            int x = getX() + i % layout.columns() * CELL;
            int y = getY() + i / layout.columns() * CELL;

            if (choice.id().equals(chosen.get())) Art.draw(graphics, cell(true, false), x, y);
            else if (choice == hovered) Art.draw(graphics, cell(false, true), x, y);
            graphics.item(choice.stack(), x + 1, y + 1);
        }
        if (shown.isEmpty()) Fonts.draw(graphics, host.textures(), host.font(), Fonts.Face.SMALL, host.scale(), "Nenhum item com esse nome",
                getX() + 2, Fonts.below(Fonts.Face.SMALL, getY() + 6), Paint.MUTED);
        if (isFocused() && !isHovered() && host.lit(this)) focus(graphics);
        if (last() == 0) return;

        int bar = getX() + width - 3;
        int grip = getY() + (height - grip()) * top / last();
        graphics.raw().fill(bar, getY(), bar + 3, getY() + height, 0xFF101014);
        graphics.raw().fill(bar, grip, bar + 3, grip + grip(), scrolling && host.lit(this) ? Paint.PRIMARY : 0xFF5D5D6B);
    }

    /** Sem o mouse em cima, diz que as setas estão aqui. */
    private void focus(Frame graphics) {
        int right = getX() + layout.columns() * CELL + 1;
        int bottom = getY() + height + 1;
        graphics.raw().fill(getX() - 1, getY() - 1, right, getY(), Paint.PRIMARY);
        graphics.raw().fill(getX() - 1, bottom - 1, right, bottom, Paint.PRIMARY);
        graphics.raw().fill(getX() - 1, getY(), getX(), bottom - 1, Paint.PRIMARY);
        graphics.raw().fill(right - 1, getY(), right, bottom - 1, Paint.PRIMARY);
    }

    @Override
    public void onRelease(MouseButtonEvent event) {
        scrolling = false;
    }

    @Override
    protected void updateWidgetNarration(NarrationElementOutput output) {
        setMessage(Component.literal("Ícone: " + chosenName()));
        defaultButtonNarrationText(output);
    }
}
