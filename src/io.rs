use std::{fs::File, io::{self, BufRead}};
use std::fs::File;
use std::path::Path;


pub enum FileType {
    Xyz,
    Pdb,
    Molden
}

pub struct FileReader {
    file_type: FileType,
}

pub impl FileReader {
    pub fn new(file_type: FileType) -> Self {
        Self { file_type }
    }
    pub fn from_file(&self, contents: &str) {
        match self.file_type{
            FileType:Xyz => {
                read_xyz(contents);
            }
            _ => None
        }
    }
}


fn read_lines<P>(filename: P) -> io::Result<io::Lines<io::BufReader<File>>> where P: AsRef<Path>, {
    let file = File::open(filename)?;
    Ok(io::BufReader::new(file).lines())
}

fn read_xyz(filename: String){
    
}
