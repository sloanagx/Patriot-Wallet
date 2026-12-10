use bitcoin::FeeRate;

use crate::WalletError;

/// A positive Bitcoin fee rate using integer arithmetic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BitcoinFeeRate(FeeRate);

impl BitcoinFeeRate {
    pub fn from_sat_per_vb(value: u64) -> Result<Self, WalletError> {
        if value == 0 {
            return Err(WalletError::InvalidFeeRate);
        }

        FeeRate::from_sat_per_vb(value)
            .map(Self)
            .ok_or(WalletError::InvalidFeeRate)
    }

    pub(crate) fn as_bitcoin(self) -> FeeRate {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_fee_rate_without_losing_precision() {
        let rate = BitcoinFeeRate::from_sat_per_vb(2).unwrap();

        assert_eq!(rate.as_bitcoin().to_sat_per_kwu(), 500);
    }

    #[test]
    fn rejects_zero_fee_rate() {
        assert_eq!(
            BitcoinFeeRate::from_sat_per_vb(0),
            Err(WalletError::InvalidFeeRate)
        );
    }

    #[test]
    fn rejects_overflowing_fee_rate() {
        assert_eq!(
            BitcoinFeeRate::from_sat_per_vb(u64::MAX),
            Err(WalletError::InvalidFeeRate)
        );
    }
}
