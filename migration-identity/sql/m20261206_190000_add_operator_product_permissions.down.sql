DELETE FROM permissions
WHERE scope = 'operator'
  AND code IN ('product.view', 'product.force_off_shelf', 'product.allow_publish');
