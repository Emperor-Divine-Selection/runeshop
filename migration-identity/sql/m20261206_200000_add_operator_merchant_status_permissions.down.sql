DELETE FROM permissions
WHERE scope = 'operator'
  AND code IN ('merchant.freeze', 'merchant.unfreeze');
