use super::*;
use gpui_kit::{PromptButton, PromptLevel};

impl Desktop {
    pub(super) fn delete_entry(
        &self,
        p: Palette,
        key: &str,
        title: &str,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let key = key.to_owned();
        let title = title.to_owned();
        let label = "移入回收站";
        let description = if self.screen.desk["kind"] == "library" {
            "资料将暂停参与检索和写作，扫描时会跳过此文件。原文件保留，可在左侧回收站恢复索引。"
        } else {
            "移入后，新建公文中将不再列出此项。已生成的文稿会保留，可在左侧回收站恢复。"
        };
        button(key.clone(),label.into(),false)
            .aria_label(format!("{label}，{title}"))
            .text_color(rgb(if p.dark{0xffb6a9}else{0xa33427}))
            .on_click(cx.listener(move|this,_,w,cx|{
                if !this.ready || this.confirming || this.dirty(cx){return}
                let question=format!("将“{title}”移入回收站？");
                this.confirming=true;
                let answer=w.prompt(PromptLevel::Warning,&question,Some(description),&[
                    PromptButton::Cancel("取消".into()),PromptButton::Other(label.into())
                ],cx);
                let id=this.screen.id.clone();
                let key=key.clone();
                cx.spawn_in(w,async move|view,cx|{
                    let approved=matches!(answer.await,Ok(1));
                    let _=view.update(cx,|this,cx|{
                        this.confirming=false;
                        if approved && this.ready && this.screen.id==id && !this.dirty(cx){
                            this.request(json!({"screen":id,"action":key,"values":{"_entryConfirmation":key}}),cx);
                        }
                        cx.notify();
                    });
                }).detach();
            }))
    }
}
