use app::models::{Enquiry, Form, Page, Site, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_form_loads_its_enquiries(_app: Application) -> laravel::Result<()> {
    let mut form = Form::factory().create().await?;
    Enquiry::factory().for_form(&form).count(2).create().await?;

    form.load(Form::enquiries).await?;

    assert_eq!(form.enquiries.len(), 2);
    assert!(form.enquiries.iter().all(|enquiry| enquiry.site_id == form.site_id));
    assert_eq!(Site::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn deleting_a_page_keeps_its_enquiries(_app: Application) -> laravel::Result<()> {
    let form = Form::factory().create().await?;
    let page = create!(Page::factory() { site_id: form.site_id }).await?;
    let enquiry = create!(Enquiry::factory().for_form(&form) { page_id: page.id }).await?;

    page.delete().await?;

    assert_eq!(Enquiry::find_or_fail(enquiry.id).await?.page_id, None);

    Ok(())
}

#[laravel::test]
async fn deleting_the_handler_keeps_the_enquiry_handled(_app: Application) -> laravel::Result<()> {
    let form = Form::factory().create().await?;
    let user = User::factory().create().await?;
    let mut enquiry = create!(Enquiry::factory().for_form(&form) {
        handled_at: laravel::now(),
        handled_by_id: user.id,
    })
    .await?;
    enquiry.load(Enquiry::handled_by).await?;
    assert_eq!(enquiry.handled_by.as_ref().map(|user| user.id), Some(user.id));

    user.delete().await?;

    let enquiry = Enquiry::find_or_fail(enquiry.id).await?;
    assert_eq!(enquiry.handled_by_id, None);
    assert!(enquiry.handled_at.is_some());

    Ok(())
}

#[laravel::test]
async fn deleting_a_site_removes_its_enquiries(_app: Application) -> laravel::Result<()> {
    let form = Form::factory().create().await?;
    Enquiry::factory().for_form(&form).create().await?;

    Site::find_or_fail(form.site_id).await?.delete().await?;

    assert_eq!(Enquiry::query().count().await?, 0);

    Ok(())
}
