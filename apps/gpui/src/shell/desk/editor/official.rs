use super::*;

impl Desktop {
    pub(super) fn official_view(&self, p: Palette, cx: &Context<Self>) -> Div {
        let mut view = stack().gap_3().child(caption(
            p,
            "填写的发文信息会用于版式预览与 WPS、Word 导出。附件栏用于列出附件名称。",
        ));
        for block in self
            .screen
            .blocks
            .iter()
            .skip_while(|block| block.kind != "panel" || block.label != "发文")
            .skip(1)
            .take_while(|block| block.kind != "panel")
        {
            view = view.child(self.block(block, cx));
        }
        view
    }
}
