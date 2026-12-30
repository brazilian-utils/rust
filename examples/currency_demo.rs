use brazilian_utils::currency::{self, number_to_words};

fn main() {
    println!("=== Demonstração do Módulo Currency ===\n");

    // Formatação de moeda
    println!("1. Formatação de moeda:");
    println!("   R$ 1.234,56: {:?}", currency::format(1234.56, None));
    println!(
        "   R$ 1.000.000,00: {:?}",
        currency::format(1_000_000.00, None)
    );
    println!("   R$ -9.876,54: {:?}\n", currency::format(-9876.54, None));

    // Conversão de números para palavras
    println!("2. Números por extenso:");
    println!("   123: {}", number_to_words(123));
    println!("   1000: {}", number_to_words(1000));
    println!("   1111: {}", number_to_words(1111));
    println!("   1.000.000: {}\n", number_to_words(1_000_000));

    // Conversão de valores em reais para texto
    println!("3. Valores em reais por extenso:");
    println!("   R$ 1,00: {}", currency::convert_to_words(1.0));
    println!("   R$ 2,50: {}", currency::convert_to_words(2.50));
    println!("   R$ 100,00: {}", currency::convert_to_words(100.0));
    println!("   R$ 1.111,11: {}", currency::convert_to_words(1111.11));
    println!(
        "   R$ 1.000.000,00: {}",
        currency::convert_to_words(1_000_000.0)
    );
    println!(
        "   R$ 1.000.000,50: {}",
        currency::convert_to_words(1_000_000.50)
    );
    println!("   R$ -50,00: {}", currency::convert_to_words(-50.0));
}
